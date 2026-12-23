import CoreMIDI
import Foundation

/// MIDI in: every source the device sees (a controller on the cable, Bluetooth, the network, another app) plays.
final class Midi: ObservableObject {
    @Published private(set) var sources: [String] = []
    /// Every source the system lists, with whether it says it is here: for the settings screen, to see what is wrong
    /// when a controller does not play.
    @Published private(set) var listed: [String] = []
    /// MIDI messages that have arrived since the app started.
    @Published private(set) var received = 0
    private var count = 0          // written by the MIDI thread, read by the timer below; a late read does no harm
    private var timer: Timer?
    private var client = MIDIClientRef()
    private var port = MIDIPortRef()
    private var connected: [MIDIEndpointRef] = []
    private let play: (UInt8, UInt8, UInt8) -> Void
    /// Every call to CoreMIDI is made here, off the thread that draws: opening MIDI can take seconds (the simulator,
    /// a Bluetooth device waking), and the screen must not wait for it.
    private let work = DispatchQueue(label: "openhorn.midi", qos: .userInitiated)

    init(play: @escaping (UInt8, UInt8, UInt8) -> Void) {
        self.play = play
        work.async { [weak self] in self?.open() }
        timer = Timer.scheduledTimer(withTimeInterval: 0.5, repeats: true) { [weak self] _ in
            if let s = self, s.received != s.count { s.received = s.count }
        }
    }

    private func open() {
        MIDIClientCreateWithBlock("OpenHorn" as CFString, &client) { [weak self] _ in
            self?.refresh()
        }
        let play = self.play
        MIDIInputPortCreateWithProtocol(client, "in" as CFString, ._1_0, &port) { [weak self] list, _ in
            // Universal MIDI Packets holding MIDI 1.0: a channel message is one word, 0x2G SS D1 D2
            for packet in list.unsafeSequence() {
                let n = Int(packet.pointee.wordCount)
                withUnsafeBytes(of: packet.pointee.words) { raw in
                    let w = raw.bindMemory(to: UInt32.self)
                    var i = 0
                    while i < n && i < w.count {
                        let word = w[i]
                        let type = word >> 28
                        if type == 2 { self?.count += 1; play(UInt8((word >> 16) & 0xFF), UInt8((word >> 8) & 0x7F), UInt8(word & 0x7F)) }
                        i += type == 3 || type == 4 ? 2 : (type == 5 ? 4 : 1)
                    }
                }
            }
        }
        connect()
    }

    /// Look again at what is there: now, and once more in a moment (a Bluetooth controller is announced before it
    /// is ready, and says it is away until then).
    func refresh() {
        work.async { [weak self] in self?.connect() }
        work.asyncAfter(deadline: .now() + 1.5) { [weak self] in self?.connect() }
    }

    private func name(_ e: MIDIObjectRef) -> String {
        var s: Unmanaged<CFString>?
        MIDIObjectGetStringProperty(e, kMIDIPropertyDisplayName, &s)
        return (s?.takeRetainedValue() as String?) ?? "MIDI source"
    }

    /// Listen to every source there is now.
    private func connect() {
        if client == 0 { return }
        for e in connected { MIDIPortDisconnectSource(port, e) }
        connected = (0..<MIDIGetNumberOfSources()).map { MIDIGetSource($0) }
        for e in connected { MIDIPortConnectSource(port, e, nil) }
        // a Bluetooth controller the phone remembers stays in the list while it is away: name only those that are here
        let away: [Bool] = connected.map { e in
            var off: Int32 = 0
            MIDIObjectGetIntegerProperty(e, kMIDIPropertyOffline, &off)
            return off != 0
        }
        let all = connected.map { name($0) }
        let names = zip(all, away).filter { !$0.1 }.map { $0.0 }
        let lines = zip(all, away).map { $0.0 + ($0.1 ? " (away)" : " (here)") }
        DispatchQueue.main.async { [weak self] in self?.sources = names; self?.listed = lines }
    }
}
