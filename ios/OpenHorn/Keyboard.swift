import SwiftUI

/// A keyboard to play without a controller: one finger, slid from key to key for a slur. The engine gives a key
/// played alone a breath of its own.
struct Keyboard: View {
    let low: Int            // the first key (a C)
    let octaves: Int
    let sounding: Int       // the key the engine plays (-1: none), lit
    let play: (UInt8, UInt8, UInt8) -> Void
    @State private var held: Int?

    private static let blackAfter: Set<Int> = [0, 1, 3, 4, 5]      // white keys with a black key to their right
    private static let whiteSteps = [0, 2, 4, 5, 7, 9, 11]

    var body: some View {
        GeometryReader { geo in
            let whites = octaves * 7 + 1
            let w = geo.size.width / CGFloat(whites)
            let h = geo.size.height
            ZStack(alignment: .topLeading) {
                ForEach(0..<whites, id: \.self) { i in
                    let key = low + 12 * (i / 7) + Keyboard.whiteSteps[i % 7]
                    RoundedRectangle(cornerRadius: 4)
                        .fill(lit(key) ? Color.orange : Color(white: 0.92))
                        .overlay(RoundedRectangle(cornerRadius: 4).stroke(Color.black.opacity(0.5), lineWidth: 1))
                        .overlay(alignment: .bottom) {
                            if i % 7 == 0 { Text("C\(key / 12 - 1)").font(.caption2).foregroundColor(.black.opacity(0.6)).padding(.bottom, 4) }
                        }
                        .frame(width: w, height: h)
                        .offset(x: CGFloat(i) * w)
                }
                ForEach(0..<(whites - 1), id: \.self) { i in
                    if Keyboard.blackAfter.contains(i % 7) {
                        let key = low + 12 * (i / 7) + Keyboard.whiteSteps[i % 7] + 1
                        RoundedRectangle(cornerRadius: 3)
                            .fill(lit(key) ? Color.orange : Color(white: 0.12))
                            .frame(width: w * 0.6, height: h * 0.6)
                            .offset(x: CGFloat(i + 1) * w - w * 0.3)
                    }
                }
            }
            // the keys are placed by offset, which leaves the stack one key wide: give it the whole width, or only
            // the first key takes a touch
            .frame(width: geo.size.width, height: h, alignment: .topLeading)
            .contentShape(Rectangle())
            .gesture(DragGesture(minimumDistance: 0)
                .onChanged { g in press(key(at: g.location, w: w, h: h, whites: whites)) }
                .onEnded { _ in press(nil) })
        }
        .onDisappear { press(nil) }
    }

    private func lit(_ key: Int) -> Bool { key == held || (held == nil && key == sounding) }

    private func key(at p: CGPoint, w: CGFloat, h: CGFloat, whites: Int) -> Int {
        let x = min(max(p.x, 0), w * CGFloat(whites) - 1)
        if p.y < h * 0.6 {
            // a black key, if the finger is on one
            let i = Int((x + w * 0.3) / w) - 1
            if i >= 0 && i < whites - 1 && Keyboard.blackAfter.contains(i % 7) && abs(x - CGFloat(i + 1) * w) <= w * 0.3 {
                return low + 12 * (i / 7) + Keyboard.whiteSteps[i % 7] + 1
            }
        }
        let i = min(Int(x / w), whites - 1)
        return low + 12 * (i / 7) + Keyboard.whiteSteps[i % 7]
    }

    /// The new key goes down before the old one comes up: a slur.
    private func press(_ key: Int?) {
        if key == held { return }
        if let k = key, (0...127).contains(k) { play(0x90, UInt8(k), 100) }
        if let old = held, (0...127).contains(old) { play(0x80, UInt8(old), 0) }
        held = key
    }
}
