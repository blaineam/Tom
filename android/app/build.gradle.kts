import groovy.json.JsonSlurper

plugins {
    id("com.android.application")
    id("org.jetbrains.kotlin.plugin.compose")
}

// Two editions. `play` is for Google Play: the free features and nothing else. `direct` is the download from GitHub and the
// F-Droid repo, which adds what src/direct holds once the release switch in ../plus/release.json is on.
@Suppress("UNCHECKED_CAST")
fun plusFile(name: String) = JsonSlurper().parse(rootProject.file("../plus/$name")) as Map<String, Any?>
val signingKey: String? = System.getenv("TOM_ANDROID_KEYSTORE")?.takeIf { it.isNotEmpty() }
// `-PtomPlusPreview` turns the switch on for a local or CI look. Never for a build that is signed to be given out.
val plusPreview = providers.gradleProperty("tomPlusPreview").isPresent
require(!(plusPreview && signingKey != null)) { "tomPlusPreview is not for signed builds" }
val plusOnSale = plusFile("release.json")["onSale"] == true || plusPreview
@Suppress("UNCHECKED_CAST")
val licensing = plusFile("endpoints.json").let { (it["environments"] as Map<String, Map<String, Any?>>).getValue(it["active"] as String) }

kotlin {
    compilerOptions {
        jvmTarget.set(org.jetbrains.kotlin.gradle.dsl.JvmTarget.JVM_17)
        allWarningsAsErrors.set(true)
    }
}

android {
    namespace = "com.blainemiller.tom"
    compileSdk { version = release(37) { minorApiLevel = 1 } }
    ndkVersion = "27.1.12297006"

    defaultConfig {
        applicationId = "com.blainemiller.tom"
        minSdk = 26
        targetSdk = 36
        versionCode = providers.gradleProperty("tomVersionCode").orNull?.toInt() ?: 1
        versionName = providers.gradleProperty("tomVersionName").orNull ?: "1.0.0"
        // arm64 for phones, x86_64 for the emulator and CI. (The Rust core is built for exactly these two.)
        ndk { abiFilters += listOf("arm64-v8a", "x86_64") }
        externalNativeBuild { cmake { arguments += "-DANDROID_STL=none" } }
    }

    flavorDimensions += "edition"
    productFlavors {
        create("play") { dimension = "edition" }
        create("direct") {
            dimension = "edition"
            buildConfigField("boolean", "PLUS_ON_SALE", plusOnSale.toString())
            buildConfigField("String", "LICENSING_URL", "\"${licensing["baseUrl"]}\"")
            buildConfigField("String[]", "LICENSING_KEYS", (licensing["publicKeys"] as List<*>).joinToString(", ", "{ ", " }") { "\"$it\"" })
            externalNativeBuild { cmake { arguments += "-DTOM_DIRECT=ON" } }
            proguardFile("src/direct/proguard-rules.pro")
        }
    }
    // The network permission arrives only with something that needs it.
    if (plusOnSale) sourceSets.getByName("direct").manifest.srcFile("src/direct/plus/AndroidManifest.xml")

    // The release key comes from the environment (CI secrets), never from the repository. Without it a release build is
    // unsigned, or signed with the debug key for a test install with `-PdebugSignedRelease`.
    if (signingKey != null) signingConfigs.create("release") {
        storeFile = File(signingKey)
        storePassword = System.getenv("TOM_ANDROID_KEYSTORE_PASSWORD")
        keyAlias = System.getenv("TOM_ANDROID_KEY_ALIAS")
        keyPassword = System.getenv("TOM_ANDROID_KEY_PASSWORD")
    }

    externalNativeBuild { cmake { path = file("src/main/cpp/CMakeLists.txt") } }

    buildTypes {
        release {
            isMinifyEnabled = true
            isShrinkResources = true
            proguardFiles(getDefaultProguardFile("proguard-android-optimize.txt"), "proguard-rules.pro")
            if (signingKey != null) signingConfig = signingConfigs.getByName("release")
            else if (providers.gradleProperty("debugSignedRelease").isPresent) signingConfig = signingConfigs.getByName("debug")
        }
    }

    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }
    buildFeatures { compose = true; buildConfig = true }

    lint {
        warningsAsErrors = false; abortOnError = true
        // "Play … on Tom" by voice in Android Auto isn't built yet; stations and saved songs are browsed there.
        disable += "MissingIntentFilterForMediaSearch"
    }

    packaging { resources.excludes += "/META-INF/{AL2.0,LGPL2.1}" }

    testOptions {
        unitTests.isReturnDefaultValues = true
        unitTests.all { test ->
            // The unit tests run the real engine on the JVM when the host library exists (android/scripts/build-host.sh).
            val host = listOf("dylib", "so").map { rootProject.layout.projectDirectory.file("host-out/libtom_jni.$it").asFile }.firstOrNull { it.exists() }
            if (host != null) test.systemProperty("tom.jni", host.absolutePath)
            test.systemProperty("tom.repo", rootProject.layout.projectDirectory.dir("..").asFile.absolutePath)
            test.testLogging { events("passed", "failed", "skipped"); showStandardStreams = true; exceptionFormat = org.gradle.api.tasks.testing.logging.TestExceptionFormat.FULL }
        }
    }
}

// The Rust core, cross-compiled to static libraries the JNI shim links (scripts/build-core.sh, cargo-ndk).
val buildTomCore = tasks.register<Exec>("buildTomCore") {
    val root = rootProject.layout.projectDirectory
    inputs.dir(root.dir("../core/src"))
    inputs.file(root.file("../core/Cargo.toml"))
    inputs.file(root.file("../core/Cargo.lock"))
    inputs.file(root.file("scripts/build-core.sh"))
    outputs.dir(root.dir("core-out"))
    commandLine("bash", root.file("scripts/build-core.sh").asFile.path)
}
tasks.named("preBuild") { dependsOn(buildTomCore) }

dependencies {
    val composeBom = platform("androidx.compose:compose-bom:2026.11.01")
    implementation(composeBom)
    implementation("androidx.compose.ui:ui")
    implementation("androidx.compose.material3:material3")
    implementation("androidx.compose.material:material-icons-extended")
    implementation("androidx.activity:activity-compose:1.10.1")
    implementation("androidx.core:core-ktx:1.15.0")
    implementation("org.jetbrains.kotlinx:kotlinx-coroutines-android:1.11.0")
    implementation("org.jetbrains.kotlinx:kotlinx-serialization-json:1.13.0")
    // Background play, lock-screen and notification controls, Android Auto browse.
    implementation("androidx.media3:media3-session:1.5.1")
    implementation("com.google.guava:guava:33.8.0-android")

    testImplementation("junit:junit:4.13.2")
    testImplementation("org.jetbrains.kotlinx:kotlinx-coroutines-test:1.11.0")
}
