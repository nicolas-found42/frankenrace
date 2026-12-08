package race;

/** Shared driver. Inputs are observations; no driver name, grid slot or identity is accepted. */
public final class Strategy {
    private static double clamp(double n, double low, double high) {
        return n < low ? low : n > high ? high : n;
    }

    public static double lookAhead(double speed) {
        return clamp(4.2 + speed * 5.2 / 600.0, 4.0, 9.8);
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
        double cornerSpeed, double grip, double limit, double time,
        double water, double forecast, double remaining, double wear, int tire, int mayPit, int finished
    ) {
        double lane = clamp(offset * 0.52, -28.0, 28.0);
        int side = 0;
        if (gapAhead > 0 && gapAhead < 8.5 && Math.abs(rivalOffset - lane) < 32) {
            side = rivalOffset > 0 ? 1 : 2;
            lane = clamp(rivalOffset + (side == 1 ? -43.0 : 43.0), -60.0, 60.0);
        }
        double aim = Math.atan2(targetDy + normalY * lane, targetDx + normalX * lane) - angle;
        double error = Math.atan2(Math.sin(aim), Math.cos(aim));
        double steer = clamp(error * 2.5, -1.0, 1.0);
        double target = Math.min(limit, cornerSpeed * 0.93 * grip);
        double pedal = speed > target + 38 ? -clamp((speed - target) / 140.0, 0.25, 0.9)
                     : speed < target - 12 ? 1.0 : 0.65;
        boolean handbrake = Math.abs(error) > 0.72 && speed > 260;
        if (speed < 25 && Math.abs(offset) > 95 && time > 1.5) {
            steer = offset > 0 ? -1 : 1;
            pedal = 1;
            handbrake = false;
        }
        if (finished != 0) {
            pedal = Math.min(pedal, 0.35);
            handbrake = false;
        }
        int order = mayPit != 0 && finished == 0 ? chooseTire(water, forecast, remaining, wear, tire) : 0;
        return (int) Math.round((steer + 1) * 500)
                | ((int) Math.round((pedal + 1) * 1000) << 10)
                | ((handbrake ? 1 : 0) << 21)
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
