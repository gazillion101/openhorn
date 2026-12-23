import Foundation

/// The instruments and their voices, as the engine lists them (oh_catalog).
struct Catalog: Decodable {
    struct Voice: Decodable, Hashable {
        let voice: Int
        let name: String
    }
    struct Instrument: Decodable, Hashable, Identifiable {
        let name: String
        let id: String
        let voices: [Voice]
    }
    struct Family: Decodable, Hashable, Identifiable {
        let name: String
        let instruments: [Instrument]
        var id: String { name }
    }
    let start: Int
    let families: [Family]

    static let shared: Catalog = {
        let text = String(cString: oh_catalog())
        return (try? JSONDecoder().decode(Catalog.self, from: Data(text.utf8))) ?? Catalog(start: 0, families: [])
    }()

    var instruments: [Instrument] { families.flatMap { $0.instruments } }

    func instrument(of voice: Int) -> Instrument? { instruments.first { $0.voices.contains { $0.voice == voice } } }

    func voiceName(_ voice: Int) -> String { instrument(of: voice)?.voices.first { $0.voice == voice }?.name ?? "" }

    /// A voice by the names it was saved under (the numbers move when presets are added).
    func find(instrument id: String, preset: String) -> Int? {
        guard let i = instruments.first(where: { $0.id == id }) else { return nil }
        return (i.voices.first { $0.name == preset } ?? i.voices.first)?.voice
    }
}
