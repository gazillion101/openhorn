import CoreAudioKit
import SwiftUI

struct ContentView: View {
    @EnvironmentObject var engine: Engine
    @EnvironmentObject var midi: Midi
    @State private var settings = false
    @State private var octave = 4

    private let catalog = Catalog.shared
    private static let names = ["C", "C♯", "D", "E♭", "E", "F", "F♯", "G", "A♭", "A", "B♭", "B"]

    var body: some View {
        VStack(spacing: 12) {
            HStack {
                instrumentMenu
                presetMenu
                Spacer()
                Button { settings = true } label: { Image(systemName: "gearshape").font(.title2) }
                    .accessibilityLabel("Settings")
            }
            if let p = engine.problem { Text(p).font(.footnote).foregroundColor(.red).frame(maxWidth: .infinity, alignment: .leading) }
            meters
            HStack {
                Image(systemName: "speaker.wave.2")
                Slider(value: Binding(get: { engine.value(.volume) }, set: { engine.set(.volume, $0) }), in: -40...6)
                Text("\(Int(engine.value(.volume).rounded())) dB").font(.footnote.monospacedDigit()).frame(width: 52, alignment: .trailing)
            }
            Spacer(minLength: 0)
            HStack {
                Button { octave = max(1, octave - 1) } label: { Image(systemName: "chevron.left") }
                Text("octave from C\(octave)").font(.footnote)
                Button { octave = min(6, octave + 1) } label: { Image(systemName: "chevron.right") }
                Spacer()
                Text(midi.sources.isEmpty ? "no MIDI controller" : midi.sources.joined(separator: ", ")).font(.footnote).foregroundColor(.secondary).lineLimit(1)
            }
            Keyboard(low: 12 * (octave + 1), octaves: 2, sounding: engine.key, play: engine.midi)
                .frame(minHeight: 120, maxHeight: 220)
        }
        .padding()
        .sheet(isPresented: $settings) { SettingsView().environmentObject(engine).environmentObject(midi) }
    }

    private var current: Catalog.Instrument? { catalog.instrument(of: engine.voice) }

    private var instrumentMenu: some View {
        Menu {
            ForEach(catalog.families) { family in
                if family.name.isEmpty {
                    ForEach(family.instruments) { i in Button(i.name) { pick(i) } }
                } else {
                    Menu(family.name) { ForEach(family.instruments) { i in Button(i.name) { pick(i) } } }
                }
            }
        } label: {
            Label(current?.name ?? "Instrument", systemImage: "music.note").font(.headline)
        }
    }

    private var presetMenu: some View {
        Menu {
            ForEach(current?.voices ?? [], id: \.voice) { v in Button(v.name) { engine.select(v.voice) } }
        } label: {
            HStack(spacing: 4) {
                Text(catalog.voiceName(engine.voice))
                if engine.playing != engine.voice { ProgressView().controlSize(.small) }
                Image(systemName: "chevron.down").font(.caption)
            }
        }
    }

    /// Another instrument: its voice of the same name if it has one, or its first.
    private func pick(_ i: Catalog.Instrument) {
        let name = catalog.voiceName(engine.voice)
        if let v = (i.voices.first { $0.name == name } ?? i.voices.first) { engine.select(v.voice) }
    }

    private var meters: some View {
        VStack(spacing: 6) {
            HStack {
                Text(engine.key < 0 ? "–" : "\(ContentView.names[engine.key % 12])\(engine.key / 12 - 1)")
                    .font(.system(.title, design: .monospaced)).frame(width: 80, alignment: .leading)
                Spacer()
            }
            MeterBars(meters: engine.meters)
        }
    }
}

/// The three bars, drawn again as the meters move; nothing else on the screen is.
struct MeterBars: View {
    @ObservedObject var meters: Meters

    var body: some View {
        VStack(spacing: 6) {
            bar("breath", Double(meters.breath), .green)
            bar("lip", Double(meters.lip) * 0.5 + 0.5, .blue)
            bar("out", Double(min(meters.peak, 1)), meters.peak > 0.98 ? .red : .orange)
        }
    }

    private func bar(_ name: String, _ value: Double, _ color: Color) -> some View {
        HStack {
            Text(name).font(.footnote).frame(width: 52, alignment: .leading)
            GeometryReader { g in
                ZStack(alignment: .leading) {
                    Capsule().fill(Color.gray.opacity(0.25))
                    Capsule().fill(color).frame(width: max(0, min(1, value)) * g.size.width)
                }
            }
            .frame(height: 8)
        }
    }
}

struct SettingsView: View {
    @EnvironmentObject var engine: Engine
    @EnvironmentObject var midi: Midi
    @Environment(\.dismiss) private var dismiss
    @State private var bluetooth = false

    private func number(_ what: Control) -> Binding<Double> {
        Binding(get: { engine.value(what) }, set: { engine.set(what, $0) })
    }
    private func flag(_ what: Control) -> Binding<Bool> {
        Binding(get: { engine.value(what) != 0 }, set: { engine.set(what, $0 ? 1 : 0) })
    }
    private func whole(_ what: Control) -> Binding<Int> {
        Binding(get: { Int(engine.value(what).rounded()) }, set: { engine.set(what, Double($0)) })
    }

    var body: some View {
        NavigationStack {
            Form {
                Section("Controller") {
                    if midi.sources.isEmpty { Text("No MIDI controller found").foregroundColor(.secondary) }
                    ForEach(midi.sources, id: \.self) { Text($0) }
                    Button("Bluetooth MIDI devices…") { bluetooth = true }
                    LoadLine(meters: engine.meters)
                    Text("The system lists: " + (midi.listed.isEmpty ? "nothing" : midi.listed.joined(separator: ", ")) + ". MIDI messages received: \(midi.received).").font(.footnote).foregroundColor(.secondary)
                    Picker("Played by", selection: whole(.playedBy)) {
                        Text("Found out from what it sends").tag(0)
                        Text("A keyboard").tag(1)
                        Text("A wind controller").tag(2)
                    }
                    Picker("Breath from", selection: whole(.breathFrom)) {
                        Text("Breath controller (CC 2)").tag(0)
                        Text("Expression (CC 11)").tag(1)
                        Text("Volume (CC 7)").tag(2)
                        Text("Aftertouch").tag(3)
                    }
                    slider("Breath sensitivity", number(.breathGain), 0.5...2, "%.2f")
                    Toggle("Pitch bend is the lip", isOn: flag(.lip))
                    slider("Lip bend range (semitones)", number(.bendRange), 0...12, "%.1f")
                }
                Section("Pitch") {
                    Stepper("Transpose: \(whole(.transpose).wrappedValue) semitones", value: whole(.transpose), in: -36...36)
                    Toggle("Wind controller transposition", isOn: flag(.written))
                }
                Section("Sound") {
                    slider("Room", number(.room), 0...2, "%.2f")
                }
                Section("Keys without a wind controller") {
                    slider("Breath", number(.keysBreath), 10...127, "%.0f")
                    slider("Vibrato", number(.keysVibrato), 0...2, "%.2f")
                    slider("One breath lasts (s)", number(.keysLung), 2...20, "%.1f")
                }
            }
            .navigationTitle("Settings")
            .navigationBarTitleDisplayMode(.inline)
            .toolbar { ToolbarItem(placement: .confirmationAction) { Button("Done") { dismiss() } } }
            .sheet(isPresented: $bluetooth, onDismiss: { midi.refresh() }) { BluetoothMidi() }
            .onAppear { midi.refresh() }
        }
    }

    private func slider(_ name: String, _ value: Binding<Double>, _ range: ClosedRange<Double>, _ format: String) -> some View {
        VStack(alignment: .leading, spacing: 2) {
            HStack {
                Text(name)
                Spacer()
                Text(String(format: format, value.wrappedValue)).font(.footnote.monospacedDigit()).foregroundColor(.secondary)
            }
            Slider(value: value, in: range)
        }
    }
}

/// How hard the phone works to make the sound: for telling whether a phone is fast enough.
struct LoadLine: View {
    @ObservedObject var meters: Meters

    var body: some View {
        Text(String(format: "Engine load: %.0f %% of the time there is; the slowest moment in the last ten seconds took %.0f %%. Near 100 %% the sound breaks up.", meters.load * 100, meters.loadMost * 100))
            .font(.footnote).foregroundColor(.secondary)
    }
}

/// Apple's list of Bluetooth MIDI devices, to connect one.
struct BluetoothMidi: UIViewControllerRepresentable {
    func makeUIViewController(context: Context) -> UINavigationController { UINavigationController(rootViewController: CABTMIDICentralViewController()) }
    func updateUIViewController(_ controller: UINavigationController, context: Context) {}
}
