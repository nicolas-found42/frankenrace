package race;

/** Shared driver. Inputs are observations; no driver name, grid slot or identity is accepted. */
public final class Strategy {
    private static double clamp(double n, double low, double high) {
        return n < low ? low : n > high ? high : n;
    }

    public static double lookAhead(double speedMps) {
        return clamp(4.2 + speedMps * 0.55, 4.2, 31.0);
    }

    private static int chooseTire(double wet, double forecast, double remaining, double wear, int tire) {
        double predicted = 0.35 * wet + 0.65 * forecast;
        double slickLoss = remaining * (5.5 * predicted + 0.6 * wear);
        double wetLoss = remaining * (1.45 * (1.0 - predicted) + 0.45);
        if (tire == 0 && slickLoss - wetLoss > 2.95) return 2; // requested wets
        if (tire == 1 && wetLoss - slickLoss > 2.95) return 1; // requested slicks
        return 0;
    }

    // Bits 0-9 steering, 10-20 signed pedal, 21 handbrake, 22-23 pit order, 24-25 passing side.
    public static int drive(
        double targetDx, double targetDy, double normalX, double normalY,
        double angle, double speed, double offset, double gapAhead, double rivalOffset,
        double cornerSpeed, double wheelbase, double limit, double steeringLimit,
        double water, double forecast, double remaining, double wear, int tire, int mayPit, int finished
    ) {
        double lane = clamp(offset * 0.35, -28.0, 28.0);
        int side = 0;
        if (gapAhead > 0 && gapAhead < 16.0 && Math.abs(rivalOffset - lane) < 32.0) {
            side = rivalOffset > lane ? 1 : 2;
            double passingLane = clamp(rivalOffset + (side == 1 ? -24.0 : 24.0), -42.0, 42.0);
            lane += (passingLane - lane) * clamp((16.0 - gapAhead) / 12.0, 0.0, 1.0);
        }
        double dx = targetDx + normalX * lane;
        double dy = targetDy + normalY * lane;
        double distance = Math.sqrt(dx * dx + dy * dy);
        double aim = Math.atan2(dy, dx) - angle;
        double error = Math.atan2(Math.sin(aim), Math.cos(aim));
        // Pure pursuit maps target bearing and distance to a wheel angle.
        double steer = Math.abs(error) > 1.57 ? (error < 0.0 ? -1.0 : 1.0)
            : clamp(Math.atan2(2.0 * wheelbase * Math.sin(error), distance) / steeringLimit, -1.0, 1.0);
        double target = Math.min(limit, cornerSpeed);
        if (Math.abs(error) > 0.65) target = Math.min(target, 75.0);
        double diff = target - speed;
        double pedal = diff < 0.0 ? clamp(diff / 35.0, -1.0, 0.0) : clamp(diff / 30.0, 0.0, 1.0);
        if (finished != 0) pedal = Math.min(pedal, 0.35);
        int order = mayPit != 0 && finished == 0 ? chooseTire(water, forecast, remaining, wear, tire) : 0;
        return (int) Math.round((steer + 1) * 500)
                | ((int) Math.round((pedal + 1) * 1000) << 10)
                | (order << 22)
                | (side << 24);
    }

    // Kotlin owns the independent manual-input path in the same compiled JVM module.
    public static double axis(double left, double right, double old, double dt) {
        return ControlsKt.steering(left, right, old, dt);
    }

    public static int pedals(int touches, int keyboard) {
        return ControlsKt.pedals(touches, keyboard);
    }
}
