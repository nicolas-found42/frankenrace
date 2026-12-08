namespace {
double clamp(double x, double lo, double hi) { return x < lo ? lo : x > hi ? hi : x; }
}
extern "C" double wearStep(double wear, double speed, double steer, double water, int wet, double dt) {
    const double scrub = steer < 0 ? -steer : steer;
    return clamp(wear + dt * speed / 620.0 * (0.003 + 0.003 * scrub)
                       * (wet ? 1.8 - water : 1.0), 0.0, 1.0);
}
extern "C" double tireGrip(double water, double wear, int wet) {
    const double compound = wet ? 0.90 + 0.095 * water : 1.0 - 0.39 * water;
    return clamp(compound * (1.0 - 0.13 * wear), 0.53, 1.02);
}
