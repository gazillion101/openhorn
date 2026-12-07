import CoreMIDI
import Foundation
// usage: send <cc value> ...   each sent as CC 102 on MIDI channel 7 (the WARBL configuration channel) to the WARBL
var client = MIDIClientRef(); MIDIClientCreate("warblcfg" as CFString, nil, nil, &client)
var out = MIDIPortRef(); MIDIOutputPortCreate(client, "out" as CFString, &out)
var got: [UInt8] = []
var inp = MIDIPortRef(); MIDIInputPortCreateWithBlock(client, "in" as CFString, &inp) { list, _ in
    var p = list.pointee.packet
    for _ in 0..<list.pointee.numPackets { let n = Int(p.length); withUnsafeBytes(of: p.data) { b in for i in 0..<min(n, 256) { got.append(b[i]) } }; p = MIDIPacketNext(&p).pointee }
}
func name(_ e: MIDIObjectRef) -> String { var s: Unmanaged<CFString>?; MIDIObjectGetStringProperty(e, kMIDIPropertyDisplayName, &s); return (s?.takeRetainedValue() as String?) ?? "" }
var dest: MIDIEndpointRef = 0
for i in 0..<MIDIGetNumberOfDestinations() { let d = MIDIGetDestination(i); if name(d).uppercased().contains("WARBL") { dest = d } }
for i in 0..<MIDIGetNumberOfSources() { let s = MIDIGetSource(i); if name(s).uppercased().contains("WARBL") { MIDIPortConnectSource(inp, s, nil) } }
if dest == 0 { print("no WARBL output found"); exit(1) }
print("sending to", name(dest))
for a in CommandLine.arguments.dropFirst() {
    let v = UInt8(a)!; var pkt = MIDIPacketList(); let p = MIDIPacketListInit(&pkt); _ = MIDIPacketListAdd(&pkt, 1024, p, 0, 3, [0xB6, 102, v]); MIDISend(out, dest, &pkt); usleep(400_000)
}
usleep(600_000)
// what the WARBL answered on its configuration channel: CC 102 values (60..62 = the preset in use, 85..87 region = default)
var cc102: [UInt8] = []; var i = 0
while i + 2 < got.count { if got[i] == 0xB6 && got[i + 1] == 102 { cc102.append(got[i + 2]); i += 3 } else { i += 1 } }
print("bytes back:", got.count, " CC102 values:", cc102.filter { ($0 >= 60 && $0 <= 62) || ($0 >= 85 && $0 <= 89) })
