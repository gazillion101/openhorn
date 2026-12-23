import CoreMIDI
import Foundation

/// MIDI in: every source the device sees (a controller on the cable, Bluetooth, the network, another app) plays.
final class Midi: ObservableObject {
    @Published private(set) var sources: [String] = []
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
    }

    private func open() {
        MIDIClientCreateWithBlock("OpenHorn" as CFString, &client) { [weak self] _ in
            self?.work.async { self?.connect() }
        }
        let play = self.play
        MIDIInputPortCreateWithProtocol(client, "in" as CFString, ._1_0, &port) { list, _ in
            // Universal MIDI Packets holding MIDI 1.0: a channel message is one word, 0x2G SS D1 D2
            for packet in list.unsafeSequence() {
                let n = Int(packet.pointee.wordCount)
                withUnsafeBytes(of: packet.pointee.words) { raw in
                    let w = raw.bindMemory(to: UInt32.self)
                    var i = 0
                    while i < n && i < w.count {
                        let word = w[i]
                        let type = word >> 28
                        if type == 2 { play(UInt8((word >> 16) & 0xFF), UInt8((word >> 8) & 0x7F), UInt8(word & 0x7F)) }
                        i += type == 3 || type == 4 ? 2 : (type == 5 ? 4 : 1)
                    }
                }
            }
        }
        connect()
    }

    private func name(_ e: MIDIObjectRef) -> String {
        var s: Unmanaged<CFString>?
        MIDIObjectGetStringProperty(e, kMIDIPropertyDisplayName, &s)
        return (s?.takeRetainedValue() as String?) ?? "MIDI source"
    }

    /// Listen to every source there is now.
    private func connect() {
        for e in connected { MIDIPortDisconnectSource(port, e) }
        connected = (0..<MIDIGetNumberOfSources()).map { MIDIGetSource($0) }
        for e in connected { MIDIPortConnectSource(port, e, nil) }
        let names = connected.map { name($0) }
        DispatchQueue.main.async { [weak self] in self?.sources = names }
    }
}
