import AVFoundation
import MediaPlayer
import Observation
#if canImport(UIKit)
import UIKit
#endif

/// Plays a rendered song through AVAudioEngine, keeps playing with the screen locked, and shows up in Now Playing
/// (lock screen, Control Centre, CarPlay) with play, pause, skip and scrubbing.
@MainActor @Observable
public final class Player {
    public private(set) var song: RenderedSong?
    public private(set) var isPlaying = false
    public private(set) var isLoading = false
    public var volume: Float = 1 { didSet { engine.mainMixerNode.outputVolume = volume } }

    /// Called when a song plays to its end (Radio starts the next one here).
    public var onFinish: (@MainActor () -> Void)?
    /// Lock-screen / headset next and previous. Nil disables the button.
    public var onNext: (@MainActor () -> Void)? { didSet { updateRemoteCommands() } }
    public var onPrevious: (@MainActor () -> Void)? { didSet { updateRemoteCommands() } }
    /// Short line under the title in Now Playing, for example "Jazz Radio".
    public var subtitle = "Tom"

    private let engine = AVAudioEngine()
    private let node = AVAudioPlayerNode()
    private let format = AVAudioFormat(commonFormat: .pcmFormatFloat32, sampleRate: RenderedSong.sampleRate, channels: 2, interleaved: false)!
    private var startFrame = 0       // frame of the song at which the scheduled buffer starts
    private var pausedFrame = 0
    private var generation = 0
    private var remoteReady = false
    /// The listener asked for music and hasn't paused it since. An interruption (a call, Siri talking) doesn't clear it.
    private var wantsToPlay = false
    /// Why the last start didn't take, for a request that has to report back.
    public private(set) var startProblem: String?

    public init() {
        engine.attach(node)
        engine.connect(node, to: engine.mainMixerNode, format: format)
        #if os(iOS)
        NotificationCenter.default.addObserver(forName: AVAudioSession.interruptionNotification, object: nil, queue: .main) { [weak self] n in
            let type = (n.userInfo?[AVAudioSessionInterruptionTypeKey] as? UInt).flatMap(AVAudioSession.InterruptionType.init)
            let shouldResume = (n.userInfo?[AVAudioSessionInterruptionOptionKey] as? UInt).map { AVAudioSession.InterruptionOptions(rawValue: $0).contains(.shouldResume) } ?? false
            Task { @MainActor in
                guard let self else { return }
                if type == .began { let wanted = self.wantsToPlay; self.pause(); self.wantsToPlay = wanted }
                else if type == .ended && shouldResume && self.wantsToPlay { self.play() }
            }
        }
        #endif
        NotificationCenter.default.addObserver(forName: .AVAudioEngineConfigurationChange, object: engine, queue: .main) { [weak self] _ in
            Task { @MainActor in self?.recoverFromRouteChange() }
        }
    }

    // MARK: transport

    /// Replace what is playing. `autoplay` false leaves it cued at the start.
    public func load(_ s: RenderedSong, autoplay: Bool = true) {
        generation += 1
        node.stop()
        song = s
        pausedFrame = 0
        startFrame = 0
        isLoading = false
        isPlaying = false
        updateNowPlaying()
        if autoplay { play() }
    }
    public func beginLoading() { isLoading = true }

    /// Swap in a re-rendered version of the same song (the listener turned a dial) without a gap in the music.
    public func replace(with s: RenderedSong) {
        let was = isPlaying
        let t = min(currentTime(), max(0, s.seconds - 0.1))
        generation += 1
        node.stop()
        isPlaying = false
        song = s
        pausedFrame = Int(t * RenderedSong.sampleRate)
        startFrame = pausedFrame
        updateNowPlaying()
        if was { play() }
    }

    public func play() {
        guard let song else { return }
        wantsToPlay = true
        if isPlaying { return }
        startProblem = nil
        activateSession()
        if pausedFrame >= song.left.count { pausedFrame = 0 }
        schedule(from: pausedFrame)
        do { if !engine.isRunning { try engine.start() } } catch {
            generation += 1; node.stop()   // drop the queued song, or the next try would play it twice
            startProblem = error.localizedDescription
            return
        }
        node.play()
        isPlaying = true
        setupRemoteCommands()
        updateNowPlaying()
    }

    /// For Siri and Shortcuts: claims the audio session before the song is written. The system lets an app start sound in the
    /// background only while it is handling the request, and writing the first song takes a moment.
    public func prepareForRequest() { wantsToPlay = true; activateSession() }

    /// For Siri and Shortcuts: returns once sound is really coming out. Siri may still be holding the speaker when the song is
    /// ready, and a start is refused then, so it tries again for a few seconds. Stops trying if the listener pauses.
    public func ensurePlaying(attempts: Int = 16, every wait: Duration = .milliseconds(300)) async -> Bool {
        for n in 0..<max(1, attempts) {
            if n > 0 { try? await Task.sleep(for: wait) }
            if !wantsToPlay { return true }   // paused meanwhile: the listener's choice, not a failure
            if Task.isCancelled { return isPlaying }
            if !isPlaying { play() } else if !engine.isRunning { recoverFromRouteChange() }   // stopped underneath us
            if isPlaying && engine.isRunning { return true }
        }
        return isPlaying
    }

    public func pause() {
        wantsToPlay = false
        guard isPlaying else { return }
        pausedFrame = currentFrame()
        generation += 1
        node.stop()
        isPlaying = false
        updateNowPlaying()
    }

    public func toggle() { isPlaying ? pause() : play() }

    public func stop() {
        wantsToPlay = false
        generation += 1
        node.stop()
        isPlaying = false
        song = nil
        MPNowPlayingInfoCenter.default().nowPlayingInfo = nil
    }

    public func seek(to seconds: Double) {
        guard let song else { return }
        let frame = max(0, min(song.left.count - 1, Int(seconds * RenderedSong.sampleRate)))
        pausedFrame = frame
        if isPlaying { generation += 1; node.stop(); schedule(from: frame); node.play() }
        updateNowPlaying()
    }

    /// Seconds into the song. Cheap: the UI asks for it every frame.
    public func currentTime() -> Double { Double(currentFrame()) / RenderedSong.sampleRate }
    public var duration: Double { song?.seconds ?? 0 }

    // MARK: internals

    private func currentFrame() -> Int {
        guard let song else { return 0 }
        guard isPlaying, let t = node.lastRenderTime, let p = node.playerTime(forNodeTime: t) else { return pausedFrame }
        return min(song.left.count, startFrame + max(0, Int(p.sampleTime)))
    }

    private func schedule(from frame: Int) {
        guard let song else { return }
        let n = song.left.count - frame
        guard n > 0, let buf = AVAudioPCMBuffer(pcmFormat: format, frameCapacity: AVAudioFrameCount(n)) else { return }
        buf.frameLength = AVAudioFrameCount(n)
        song.left.withUnsafeBufferPointer { src in buf.floatChannelData![0].update(from: src.baseAddress! + frame, count: n) }
        song.right.withUnsafeBufferPointer { src in buf.floatChannelData![1].update(from: src.baseAddress! + frame, count: n) }
        startFrame = frame
        let g = generation
        node.scheduleBuffer(buf, completionCallbackType: .dataPlayedBack) { [weak self] _ in
            Task { @MainActor in self?.finished(generation: g) }
        }
    }

    private func finished(generation g: Int) {
        guard g == generation, isPlaying else { return }
        isPlaying = false
        pausedFrame = 0
        updateNowPlaying()
        onFinish?()
    }

    private func recoverFromRouteChange() {
        guard isPlaying else { return }
        let f = currentFrame()
        generation += 1
        node.stop()
        schedule(from: f)
        try? engine.start()
        node.play()
    }

    private func activateSession() {
        #if os(iOS)
        let s = AVAudioSession.sharedInstance()
        try? s.setCategory(.playback, mode: .default)
        do { try s.setActive(true) } catch { startProblem = error.localizedDescription }
        #endif
    }

    // MARK: Now Playing

    private func updateNowPlaying() {
        guard let song else { return }
        var info: [String: Any] = [
            MPMediaItemPropertyTitle: song.song.title,
            MPMediaItemPropertyArtist: subtitle,
            MPMediaItemPropertyPlaybackDuration: song.seconds,
            MPNowPlayingInfoPropertyElapsedPlaybackTime: Double(isPlaying ? currentFrame() : pausedFrame) / RenderedSong.sampleRate,
            MPNowPlayingInfoPropertyPlaybackRate: isPlaying ? 1.0 : 0.0,
        ]
        if let art = CoverArt.artwork(style: song.song.style, title: song.song.title) ?? Self.artwork { info[MPMediaItemPropertyArtwork] = art }
        MPNowPlayingInfoCenter.default().nowPlayingInfo = info
        MPNowPlayingInfoCenter.default().playbackState = isPlaying ? .playing : .paused
    }

    /// Set by the app: the gecko on the lock screen.
    nonisolated(unsafe) public static var artwork: MPMediaItemArtwork?

    private func setupRemoteCommands() {
        guard !remoteReady else { return }
        remoteReady = true
        let c = MPRemoteCommandCenter.shared()
        // @Sendable keeps these off the main actor: MediaPlayer picks the thread, and each one hops to the main actor itself.
        c.playCommand.addTarget { @Sendable [weak self] _ in Task { @MainActor in self?.play() }; return .success }
        c.pauseCommand.addTarget { @Sendable [weak self] _ in Task { @MainActor in self?.pause() }; return .success }
        c.togglePlayPauseCommand.addTarget { @Sendable [weak self] _ in Task { @MainActor in self?.toggle() }; return .success }
        c.nextTrackCommand.addTarget { @Sendable [weak self] _ in Task { @MainActor in self?.onNext?() }; return .success }
        c.previousTrackCommand.addTarget { @Sendable [weak self] _ in Task { @MainActor in self?.onPrevious?() }; return .success }
        c.changePlaybackPositionCommand.addTarget { @Sendable [weak self] e in
            guard let e = e as? MPChangePlaybackPositionCommandEvent else { return .commandFailed }
            let t = e.positionTime
            Task { @MainActor in self?.seek(to: t) }
            return .success
        }
        updateRemoteCommands()
    }

    private func updateRemoteCommands() {
        let c = MPRemoteCommandCenter.shared()
        c.nextTrackCommand.isEnabled = onNext != nil
        c.previousTrackCommand.isEnabled = onPrevious != nil
    }
}
