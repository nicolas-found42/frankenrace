class RaceEngineer
  def self.call(wet, gain, phase, compound, lap, deficit)
    return "Hold the brakes. Crew on the wheels." if phase == 3
    return "Pit limiter on. Follow the service lane." if phase == 2
    return "Box confirmed. Entry is on the home straight." if phase == 1
    return "Wets fitted. Use the grip on exit." if phase == 4 && compound == 1
    return "Box for wets. The next sectors are filling up." if wet > 0.50 && compound == 0 && lap < 3
    return "Closing at #{gain.round(1)} seconds per sector. Keep pushing." if gain > 0.25
    return "Gap ahead #{deficit.round(1)} seconds." if deficit > 0.15
    return "Last lap. Bring it home." if lap == 3
    wet > 0.24 ? "Water on the racing line. Be smooth." : "Track clear. Tires coming up."
  end
end
