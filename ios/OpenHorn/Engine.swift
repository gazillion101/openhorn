import AVFoundation
import Combine
import UIKit

/// The engine's controls (openhorn.h, oh_app_set): the number, the name each is saved under, where it starts.
enum Control: Int, CaseIterable {
    case volume = 0, transpose, written, room, breathFrom, breathGain, lip, bendRange, keysBreath, keysVibrato, keysLung, playedBy

    var saved: String { String(describing: self) }
    var start: Double {
        switch self {
        case .volume, .transpose, .written, .breathFrom, .playedBy: return 0
        case .room, .breathGain, .lip, .keysVibrato: return 1
        case .bendRange: return 2
        case .keysBreath: return 90
        case .keysLung: return 7
        }
    }
}

/// What moves all the time while playing: breath, lip and the output's peak. Kept apart from `Engine`, so that only
/// the three bars are drawn again thirty times a second, not the whole screen with its menus and keyboard.
final class Meters: ObservableObject {
    @Published fileprivate(set) var breath: Float = 0
    @Published fileprivate(set) var lip: Float = 0
    @Published fileprivate(set) var peak: Float = 0
    /// How much of its time the engine takes to make the sound, 0..1 and above: over all the sound of the last half
    /// second, and the slowest single block of the last ten seconds. Brought up to date twice a second.
    @Published fileprivate(set) var load: Float = 0
    @Published fileprivate(set) var loadMost: Float = 0
}

/// The sound: the engine behind the device's audio output, the voice playing, the controls.
final class Engine: ObservableObject {
    @Published private(set) var running = false
    @Published private(set) var problem: String?
    /// The voice asked for; `playing` follows when the engine has it ready.
    @Published private(set) var voice: Int
    @Published private(set) var playing = -1
    @Published private(set) var key = -1
    let meters = Meters()

    private let app: OpaquePointer
    private let audio = AVAudioEngine()
    private var source: AVAudioSourceNode?
    private var rate: Double = 48000
    private let making = DispatchQueue(label: "openhorn.voice", qos: .userInitiated)
    private var timer: Timer?
    private var watching: [NSObjectProtocol] = []
    private var loads: [Float] = []          // the slowest block of each tick, for the last ten seconds
    private var usual: [Float] = []          // the load over each tick's sound, for the last half second

    init() {
        let c = Catalog.shared
        let d = UserDefaults.standard
        let saved = d.string(forKey: "instrument").flatMap { c.find(instrument: $0, preset: d.string(forKey: "preset") ?? "") }
        voice = saved ?? c.start
        app = oh_app_new(48000)!
        for c in Control.allCases {
            oh_app_set(app, UInt32(c.rawValue), d.object(forKey: c.saved) == nil ? c.start : d.double(forKey: c.saved))
        }
        let nc = NotificationCenter.default
        watching.append(nc.addObserver(forName: AVAudioSession.routeChangeNotification, object: nil, queue: .main) { [weak self] _ in self?.restart() })
        watching.append(nc.addObserver(forName: AVAudioSession.mediaServicesWereResetNotification, object: nil, queue: .main) { [weak self] _ in self?.restart() })
        watching.append(nc.addObserver(forName: AVAudioSession.interruptionNotification, object: nil, queue: .main) { [weak self] n in
            let ended = (n.userInfo?[AVAudioSessionInterruptionTypeKey] as? UInt) == AVAudioSession.InterruptionType.ended.rawValue
            if ended { self?.restart() }
        })
        watching.append(nc.addObserver(forName: UIApplication.didBecomeActiveNotification, object: nil, queue: .main) { [weak self] _ in
            if self?.audio.isRunning == false { self?.restart() }
        })
        start()
        timer = Timer.scheduledTimer(withTimeInterval: 1.0 / 30.0, repeats: true) { [weak self] _ in self?.meter() }
    }

    deinit {
        timer?.invalidate()
        watching.forEach { NotificationCenter.default.removeObserver($0) }
        audio.stop()
        oh_app_free(app)
    }

    func value(_ c: Control) -> Double {
        let d = UserDefaults.standard
        return d.object(forKey: c.saved) == nil ? c.start : d.double(forKey: c.saved)
    }

    func set(_ c: Control, _ value: Double) {
        UserDefaults.standard.set(value, forKey: c.saved)
        oh_app_set(app, UInt32(c.rawValue), value)
        objectWillChange.send()
    }

    func midi(_ status: UInt8, _ d1: UInt8, _ d2: UInt8) { oh_app_midi(app, status, d1, d2) }

    func select(_ v: Int) {
        voice = v
        let c = Catalog.shared
        if let i = c.instrument(of: v) {
            UserDefaults.standard.set(i.id, forKey: "instrument")
            UserDefaults.standard.set(c.voiceName(v), forKey: "preset")
        }
        let app = self.app
        making.async { oh_app_select(app, UInt32(v)) }
    }

    private func meter() {
        var m = OHMeter()
        oh_app_meter(app, &m)
        if Int(m.voice) != playing { playing = Int(m.voice) }
        if Int(m.key) != key { key = Int(m.key) }
        if abs(m.breath - meters.breath) > 0.004 { meters.breath = m.breath }
        if abs(m.lip - meters.lip) > 0.004 { meters.lip = m.lip }
        let p = max(m.peak, meters.peak * 0.85)
        if abs(p - meters.peak) > 0.002 { meters.peak = p < 0.001 ? 0 : p }
        loads.append(m.load)
        if loads.count > 300 { loads.removeFirst(loads.count - 300) }
        if m.usual > 0 { usual.append(m.usual) }
        if loads.count % 15 == 0 {
            if !usual.isEmpty { meters.load = usual.reduce(0, +) / Float(usual.count) }
            usual.removeAll(keepingCapacity: true)
            meters.loadMost = loads.max() ?? 0
        }
    }

    private func restart() {
        audio.stop()
        if let s = source { audio.detach(s) }
        source = nil
        start()
    }

    private func start() {
        let session = AVAudioSession.sharedInstance()
        do {
            try session.setCategory(.playback, mode: .default, options: [])
            try session.setPreferredSampleRate(48000)
            try session.setPreferredIOBufferDuration(0.005)
            try session.setActive(true)
        } catch {
            problem = "The audio output could not be opened: \(error.localizedDescription)"
        }
        let now = session.sampleRate > 0 ? session.sampleRate : 48000
        let changed = now != rate
        rate = now
        oh_app_set_rate(app, rate)
        guard let format = AVAudioFormat(standardFormatWithSampleRate: rate, channels: 2) else {
            problem = "The audio output has no stereo format."
            return
        }
        let app = self.app
        let node = AVAudioSourceNode(format: format) { _, _, frames, list -> OSStatus in
            let buffers = UnsafeMutableAudioBufferListPointer(list)
            guard buffers.count >= 2, let l = buffers[0].mData, let r = buffers[1].mData else {
                for b in buffers { if let p = b.mData { memset(p, 0, Int(b.mDataByteSize)) } }
                return noErr
            }
            oh_app_render(app, l.assumingMemoryBound(to: Float.self), r.assumingMemoryBound(to: Float.self), frames)
            return noErr
        }
        source = node
        audio.attach(node)
        audio.connect(node, to: audio.mainMixerNode, format: format)
        do {
            try audio.start()
            running = true
            problem = nil
        } catch {
            running = false
            problem = "The sound could not be started: \(error.localizedDescription)"
        }
        // a voice is made for the output's rate: the first time, and again when the rate has changed
        if playing < 0 || changed { select(voice) }
    }
}
