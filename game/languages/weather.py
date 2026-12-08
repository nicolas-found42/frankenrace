def wetness(time, sector, session):
    # A moving shower reaches each drainage basin at a different time.
    if session == 0:
        return 0.0
    onset = (4.5 if session == 2 else 8.0) + sector * 0.90
    age = time - onset
    if age <= 0:
        return 0.0
    maximum = (0.94 if session == 2 else 0.24) - (sector % 3) * 0.035
    rise = min(1.0, age / 4.5)
    drainage = max(0.0, age - (19.0 if session == 2 else 4.0))
    return max(0.0, maximum * rise - drainage * (0.023 + sector * 0.001))

def rain(time, sector, session):
    age = time - ((4.5 if session == 2 else 8.0) + sector * 0.90)
    if session == 0 or age <= 0:
        return 0.0
    duration = 18.5 if session == 2 else 4.0
    return max(0.0, min(1.0, age / 2.0, (duration - age) / 2.0)) * (1.0 if session == 2 else 0.35)

