namespace Frankenrace;

public enum PitPhase { Track, Requested, Lane, Service, Exit }

public static class PitCrew {
    // Return the next state from the car's position and elapsed service clock.
    public static int Advance(int state, int request, int inEntry, int millis) {
        if (state == (int)PitPhase.Track) return request != 0 ? 1 : 0;
        if (state == (int)PitPhase.Requested) return inEntry != 0 ? 2 : 1;
        if (state == (int)PitPhase.Lane) return millis >= 500 ? 3 : 2;
        if (state == (int)PitPhase.Service) return millis >= 2000 ? 4 : 3;
        return millis >= 600 ? 0 : 4;
    }
}
