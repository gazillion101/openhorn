import SwiftUI

@main
struct OpenHornApp: App {
    @StateObject private var engine: Engine
    @StateObject private var midi: Midi

    init() {
        let e = Engine()
        _engine = StateObject(wrappedValue: e)
        _midi = StateObject(wrappedValue: Midi(play: { [weak e] s, a, b in e?.midi(s, a, b) }))
    }

    var body: some Scene {
        WindowGroup {
            ContentView()
                .environmentObject(engine)
                .environmentObject(midi)
                .onAppear { UIApplication.shared.isIdleTimerDisabled = true }      // the screen stays on while playing
        }
    }
}
