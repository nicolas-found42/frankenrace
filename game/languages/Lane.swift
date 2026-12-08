// Circuit station is measured in the same 320 segments as the timing loop.
// Positive offsets lead outwards from the main straight towards the garages.
private func smooth(_ x: Double) -> Double {
    let u = min(1.0, max(0.0, x))
    return u*u*(3.0-2.0*u)
}
@_cdecl("laneOffset")
public func laneOffset(_ s: Double) -> Double {
    let t = s < 12.0 ? s + 320.0 : s
    return 153.0 * smooth((t-260.0)/24.0) * smooth((330.0-t)/25.0)
}
@_cdecl("stallStation")
public func stallStation(_ slot: Int32) -> Double { 285.25 + 5.7*Double(slot) }
@_cdecl("serviceOffset")
public func serviceOffset(_ s: Double, _ slot: Int32) -> Double {
    let box = stallStation(slot)
    let approach = smooth((s-box+4.8)/4.8)
    let release = smooth((box+4.5-s)/4.5)
    return laneOffset(s) + 64.0*approach*release
}
