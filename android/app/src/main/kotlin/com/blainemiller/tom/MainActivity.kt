package com.blainemiller.tom

import android.Manifest
import android.content.ComponentName
import android.content.Intent
import android.content.pm.PackageManager
import android.os.Build
import android.os.Bundle
import androidx.activity.ComponentActivity
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.core.content.ContextCompat
import androidx.media3.session.MediaController
import androidx.media3.session.SessionToken
import com.blainemiller.tom.playback.TomService
import com.blainemiller.tom.ui.TomRoot
import com.blainemiller.tom.ui.TomTheme
import com.google.common.util.concurrent.ListenableFuture

class MainActivity : ComponentActivity() {
    private var controller: ListenableFuture<MediaController>? = null
    private val notifications = registerForActivityResult(ActivityResultContracts.RequestPermission()) { }

    private val model: AppModel get() = (application as TomApp).model

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        enableEdgeToEdge()
        setContent {
            TomTheme {
                val playing by model.player.state.collectAsState()
                // The first time music starts, ask for the notification (Android 13+) so the lock-screen controls can show.
                LaunchedEffect(playing.isPlaying) { if (playing.isPlaying) askForNotifications() }
                TomRoot(model)
            }
        }
        if (savedInstanceState == null) handle(intent)
    }

    @androidx.annotation.OptIn(androidx.media3.common.util.UnstableApi::class)   // TomService is a media library service
    override fun onStart() {
        super.onStart()
        // A controller keeps the media service bound while the screen is open; the service itself outlives the screen while music plays.
        val token = SessionToken(this, ComponentName(this, TomService::class.java))
        controller = MediaController.Builder(this, token).buildAsync()
        model.extras?.onForeground()
    }

    override fun onStop() {
        controller?.let { MediaController.releaseFuture(it) }
        controller = null
        super.onStop()
    }

    override fun onNewIntent(intent: Intent) {
        super.onNewIntent(intent)
        handle(intent)
    }

    private fun handle(intent: Intent?) {
        val link = when (intent?.action) {
            Intent.ACTION_VIEW -> intent.data?.toString()
            Intent.ACTION_SEND -> intent.getStringExtra(Intent.EXTRA_TEXT)
            else -> null
        } ?: return
        intent?.action = null
        model.open(link)
    }

    private fun askForNotifications() {
        if (Build.VERSION.SDK_INT >= 33 && ContextCompat.checkSelfPermission(this, Manifest.permission.POST_NOTIFICATIONS) != PackageManager.PERMISSION_GRANTED) {
            notifications.launch(Manifest.permission.POST_NOTIFICATIONS)
        }
    }
}
