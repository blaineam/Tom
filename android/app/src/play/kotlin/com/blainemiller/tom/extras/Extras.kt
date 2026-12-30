package com.blainemiller.tom.extras

import androidx.compose.runtime.Composable
import com.blainemiller.tom.AppModel
import com.blainemiller.tom.engine.RenderedSong
import kotlinx.coroutines.CoroutineScope
import java.io.File

// The Google Play edition adds nothing to the screens: these stand-ins draw nothing and there is nothing behind them.
// tools/check-play-purity.sh reads the finished bundle and fails if it names anything this edition does not have.

class Extras private constructor() { fun onForeground() = Unit }

@Suppress("UNUSED_PARAMETER")
fun createExtras(model: AppModel, dataDir: File, cacheDir: File, scope: CoroutineScope): Extras? = null

@Suppress("UNUSED_PARAMETER") @Composable fun ExtrasHost(model: AppModel) = Unit
@Suppress("UNUSED_PARAMETER") @Composable fun TitleExtras(model: AppModel) = Unit
@Suppress("UNUSED_PARAMETER") @Composable fun ComposerExtras(model: AppModel) = Unit
@Suppress("UNUSED_PARAMETER") @Composable fun ExportExtras(model: AppModel, rendered: RenderedSong, onDone: () -> Unit) = Unit
