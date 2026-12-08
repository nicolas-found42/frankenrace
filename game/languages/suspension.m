% Vertical displacement following a wheel impact, as a damped impulse response.
% t is seconds since impact. Amplitude depends on the wheel's kerb speed.
kerb = @(t, amplitude) amplitude * exp(-8*t) * sin(29*t);
% Body roll as lateral acceleration loads the outside wheels.
roll = @(lateral) 1.8 * tanh(lateral / 420);
