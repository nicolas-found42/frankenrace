//! Native host process workers for Python (`weather.py`), Ruby (`radio.rb`),
//! Perl (`diary.pl`), Bash (`drill.sh`), F# (`Season.dll`), Dart (`dart_dashboard`),
//! COBOL (`cobol_classification`), and R (`Rscript coach.R`), with portable `wasm32`
//! fallbacks for the secondary GH Pages target.

use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DrillPreset {
    pub station: f64,
    pub speed: f64,
    pub lateral: f64,
    pub tire: String,
    pub water: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DartSeries {
    pub color: String,
    pub points: Vec<[f64; 2]>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DartComparison {
    pub readout: String,
    #[serde(rename = "cursorX")]
    pub cursor_x: f64,
    pub series: Vec<DartSeries>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WeatherSample {
    pub water: [f64; 6],
    pub forecast: [f64; 6],
    pub showers: [f64; 6],
}

#[cfg(not(target_arch = "wasm32"))]
mod native {
    use super::*;
    use std::io::{BufRead, BufReader, Write};
    use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};

    struct LineWorker {
        _child: Child,
        stdin: ChildStdin,
        stdout: BufReader<ChildStdout>,
    }

    impl LineWorker {
        fn spawn(program: &str, args: &[&str]) -> Result<Self, String> {
            let mut child = Command::new(program)
                .args(args)
                .stdin(Stdio::piped())
                .stdout(Stdio::piped())
                .stderr(Stdio::inherit())
                .spawn()
                .map_err(|e| format!("Failed spawning {program}: {e}"))?;
            let stdin = child.stdin.take().ok_or("Missing worker stdin")?;
            let stdout = BufReader::new(child.stdout.take().ok_or("Missing worker stdout")?);
            Ok(Self {
                _child: child,
                stdin,
                stdout,
            })
        }

        fn call(&mut self, line: &str) -> Result<String, String> {
            self.stdin
                .write_all(line.as_bytes())
                .and_then(|_| self.stdin.write_all(b"\n"))
                .and_then(|_| self.stdin.flush())
                .map_err(|e| format!("Worker write failed: {e}"))?;
            let mut reply = String::new();
            self.stdout
                .read_line(&mut reply)
                .map_err(|e| format!("Worker read failed: {e}"))?;
            Ok(reply.trim_end_matches(['\r', '\n']).to_string())
        }
    }

    pub struct NativeWorkers {
        python: LineWorker,
        ruby: LineWorker,
        perl: LineWorker,
        out_dir: PathBuf,
        root_dir: PathBuf,
    }

    impl NativeWorkers {
        pub fn new(root_dir: PathBuf, out_dir: PathBuf) -> Result<Self, String> {
            let py_path = root_dir.join("languages/python/weather.py");
            let py_driver = format!(
                concat!(
                    "import sys, json, importlib.util\n",
                    "spec = importlib.util.spec_from_file_location('weather', r'{}')\n",
                    "mod = importlib.util.module_from_spec(spec)\n",
                    "spec.loader.exec_module(mod)\n",
                    "for line in sys.stdin:\n",
                    "    req = json.loads(line)\n",
                    "    t, sc, ft = req['t'], req['sc'], req['ft']\n",
                    "    w = [mod.wetness(t, i, sc) for i in range(6)]\n",
                    "    f = [mod.wetness(ft, i, sc) for i in range(6)]\n",
                    "    r = [mod.rain(t, i, sc) for i in range(6)]\n",
                    "    sys.stdout.write(json.dumps({{'water': w, 'forecast': f, 'showers': r}}) + '\\n')\n",
                    "    sys.stdout.flush()\n",
                ),
                py_path.display()
            );
            let python = LineWorker::spawn("python3", &["-u", "-c", &py_driver])?;

            let rb_path = root_dir.join("languages/ruby/radio.rb");
            let rb_driver = format!(
                concat!(
                    "require 'json'\n",
                    "load '{}'\n",
                    "$stdout.sync = true\n",
                    "$stdin.each_line do |line|\n",
                    "  a = JSON.parse(line)\n",
                    "  puts RaceEngineer.call(a[0].to_f, a[1].to_f, a[2].to_i, a[3].to_i, a[4].to_i, a[5].to_f)\n",
                    "end\n",
                ),
                rb_path.display()
            );
            let ruby = LineWorker::spawn("ruby", &["-e", &rb_driver])?;

            let pl_path = root_dir.join("languages/perl/diary.pl");
            let pl_driver = format!(
                concat!(
                    "use strict; use warnings; $| = 1;\n",
                    "do '{}'; die $@ if $@;\n",
                    "while (my $line = <STDIN>) {{\n",
                    "    chomp $line;\n",
                    "    my ($q, $lap, $note) = split(/\\t/, $line, 3);\n",
                    "    print matches_event($q // '', $note // '', ($lap // 0) + 0), \"\\n\";\n",
                    "}}\n",
                ),
                pl_path.display()
            );
            let perl = LineWorker::spawn("perl", &["-e", &pl_driver])?;

            Ok(Self {
                python,
                ruby,
                perl,
                out_dir,
                root_dir,
            })
        }

        pub fn sample_weather(
            &mut self,
            time: f64,
            forecast_time: f64,
            session_code: i32,
        ) -> Result<WeatherSample, String> {
            let req = format!(
                r#"{{"t":{time},"ft":{forecast_time},"sc":{session_code}}}"#
            );
            let reply = self.python.call(&req)?;
            serde_json::from_str(&reply).map_err(|e| format!("Python weather parse error: {e}"))
        }

        pub fn call_radio(
            &mut self,
            wet: f64,
            gain: f64,
            phase: i32,
            compound: i32,
            lap: i32,
            deficit: f64,
        ) -> Result<String, String> {
            let req = format!("[{wet},{gain},{phase},{compound},{lap},{deficit}]");
            self.ruby.call(&req)
        }

        pub fn diary_matches(&mut self, query: &str, note: &str, lap: i32) -> Result<bool, String> {
            let clean_q = query.replace(['\t', '\n', '\r'], " ");
            let clean_n = note.replace(['\t', '\n', '\r'], " ");
            let reply = self.perl.call(&format!("{clean_q}\t{lap}\t{clean_n}"))?;
            Ok(reply.trim() == "1")
        }

        pub fn run_bash_drill(&self, surface: &str) -> Result<DrillPreset, String> {
            let script = self.root_dir.join("languages/bash/drill.sh");
            let out = Command::new("bash")
                .arg(&script)
                .env("SURFACE", surface)
                .output()
                .map_err(|e| format!("Failed running bash drill.sh: {e}"))?;
            if !out.status.success() {
                return Err(format!(
                    "drill.sh failed: {}",
                    String::from_utf8_lossy(&out.stderr)
                ));
            }
            let stdout = String::from_utf8_lossy(&out.stdout);
            let parts: Vec<&str> = stdout.split_whitespace().collect();
            if parts.len() != 5 {
                return Err(format!("Unexpected drill.sh output: {stdout}"));
            }
            Ok(DrillPreset {
                station: parts[0].parse().map_err(|_| "bad station")?,
                speed: parts[1].parse().map_err(|_| "bad speed")?,
                lateral: parts[2].parse().map_err(|_| "bad lateral")?,
                tire: parts[3].to_string(),
                water: parts[4].parse::<f64>().map_err(|_| "bad water")? / 100.0,
            })
        }

        pub fn validate_season_fsharp(&self, json: &str) -> Result<String, String> {
            let dll = self.out_dir.join("fsharp/Season.dll");
            let home = std::env::var("HOME").unwrap_or_default();
            let dotnet = [
                "dotnet".to_string(),
                format!("{home}/Library/Application Support/dotnetup/dotnet/dotnet"),
            ]
            .into_iter()
            .find(|p| p == "dotnet" || PathBuf::from(p).is_file())
            .unwrap_or_else(|| "dotnet".into());

            let mut child = Command::new(&dotnet)
                .arg(&dll)
                .stdin(Stdio::piped())
                .stdout(Stdio::piped())
                .stderr(Stdio::piped())
                .spawn()
                .map_err(|e| format!("Failed spawning F# Season.dll: {e}"))?;
            if let Some(mut stdin) = child.stdin.take() {
                stdin
                    .write_all(json.as_bytes())
                    .map_err(|e| format!("Failed writing F# stdin: {e}"))?;
            }
            let out = child
                .wait_with_output()
                .map_err(|e| format!("F# wait failed: {e}"))?;
            if !out.status.success() {
                return Err(String::from_utf8_lossy(&out.stderr).trim().to_string());
            }
            Ok(String::from_utf8_lossy(&out.stdout).to_string())
        }

        pub fn compare_laps_dart(&self, request_json: &str) -> Result<DartComparison, String> {
            let bin = self.out_dir.join("dart_dashboard");
            let mut child = Command::new(&bin)
                .stdin(Stdio::piped())
                .stdout(Stdio::piped())
                .stderr(Stdio::piped())
                .spawn()
                .map_err(|e| format!("Failed spawning Dart binary: {e}"))?;
            if let Some(mut stdin) = child.stdin.take() {
                stdin
                    .write_all(request_json.as_bytes())
                    .and_then(|_| stdin.write_all(b"\n"))
                    .map_err(|e| format!("Failed writing Dart stdin: {e}"))?;
            }
            let out = child
                .wait_with_output()
                .map_err(|e| format!("Dart wait failed: {e}"))?;
            if !out.status.success() {
                return Err(String::from_utf8_lossy(&out.stderr).to_string());
            }
            serde_json::from_slice(&out.stdout)
                .map_err(|e| format!("Dart comparison JSON error: {e}"))
        }

        pub fn format_cobol_row(
            &self,
            rank: i32,
            driver: &str,
            total_cs: i64,
            best_cs: i64,
        ) -> Result<String, String> {
            let bin = self.out_dir.join("cobol_classification");
            let mut child = Command::new(&bin)
                .stdin(Stdio::piped())
                .stdout(Stdio::piped())
                .stderr(Stdio::piped())
                .spawn()
                .map_err(|e| format!("Failed spawning COBOL binary: {e}"))?;
            let payload = format!("{rank}\n{driver}\n{total_cs}\n{best_cs}\n");
            if let Some(mut stdin) = child.stdin.take() {
                stdin
                    .write_all(payload.as_bytes())
                    .map_err(|e| format!("Failed writing COBOL stdin: {e}"))?;
            }
            let out = child
                .wait_with_output()
                .map_err(|e| format!("COBOL wait failed: {e}"))?;
            if !out.status.success() {
                return Err(String::from_utf8_lossy(&out.stderr).to_string());
            }
            Ok(String::from_utf8_lossy(&out.stdout)
                .trim_end_matches(['\r', '\n'])
                .to_string())
        }

        pub fn run_r_consistency(&self, values: &[f64]) -> Result<(usize, f64, f64), String> {
            let r_path = self.root_dir.join("languages/r/coach.R");
            let vec_str = values
                .iter()
                .map(|v| format!("{v:.6}"))
                .collect::<Vec<_>>()
                .join(",");
            let expr = format!(
                "source('{}'); res <- consistency(c({vec_str})); cat(res[1], res[2], res[3], '\\n')",
                r_path.display()
            );
            let out = Command::new("Rscript")
                .args(["-e", &expr])
                .output()
                .map_err(|e| format!("Failed running Rscript: {e}"))?;
            if !out.status.success() {
                return Err(String::from_utf8_lossy(&out.stderr).to_string());
            }
            let stdout = String::from_utf8_lossy(&out.stdout);
            let nums: Vec<f64> = stdout
                .split_whitespace()
                .filter_map(|s| s.parse::<f64>().ok())
                .collect();
            if nums.len() < 3 {
                return Err(format!("Unexpected Rscript output: {stdout}"));
            }
            Ok((nums[0].round() as usize, nums[1], nums[2]))
        }
    }
}

#[cfg(not(target_arch = "wasm32"))]
pub use native::NativeWorkers;

#[cfg(target_arch = "wasm32")]
pub struct NativeWorkers;

#[cfg(target_arch = "wasm32")]
impl NativeWorkers {
    pub fn new(_root_dir: PathBuf, _out_dir: PathBuf) -> Result<Self, String> {
        Ok(Self)
    }
    pub fn sample_weather(
        &mut self,
        time: f64,
        forecast_time: f64,
        session_code: i32,
    ) -> Result<WeatherSample, String> {
        let wetness = |t: f64, sector: usize, s: i32| -> f64 {
            if s == 0 {
                return 0.0;
            }
            let onset = (if s == 2 { 4.5 } else { 8.0 }) + sector as f64 * 0.90;
            let age = t - onset;
            if age <= 0.0 {
                return 0.0;
            }
            let max_w = (if s == 2 { 0.94 } else { 0.24 }) - (sector % 3) as f64 * 0.035;
            let rise = (age / 4.5).min(1.0);
            let drain = (age - if s == 2 { 19.0 } else { 4.0 }).max(0.0);
            (max_w * rise - drain * (0.023 + sector as f64 * 0.001)).max(0.0)
        };
        let rain = |t: f64, sector: usize, s: i32| -> f64 {
            let age = t - ((if s == 2 { 4.5 } else { 8.0 }) + sector as f64 * 0.90);
            if s == 0 || age <= 0.0 {
                return 0.0;
            }
            let dur = if s == 2 { 18.5 } else { 4.0 };
            (age / 2.0).min((dur - age) / 2.0).min(1.0).max(0.0) * if s == 2 { 1.0 } else { 0.35 }
        };
        let mut water = [0.0; 6];
        let mut forecast = [0.0; 6];
        let mut showers = [0.0; 6];
        for i in 0..6 {
            water[i] = wetness(time, i, session_code);
            forecast[i] = wetness(forecast_time, i, session_code);
            showers[i] = rain(time, i, session_code);
        }
        Ok(WeatherSample {
            water,
            forecast,
            showers,
        })
    }
    pub fn call_radio(
        &mut self,
        wet: f64,
        gain: f64,
        phase: i32,
        compound: i32,
        lap: i32,
        deficit: f64,
    ) -> Result<String, String> {
        let msg = if phase == 3 {
            "Hold the brakes. Crew on the wheels.".into()
        } else if phase == 2 {
            "Pit limiter on. Follow the service lane.".into()
        } else if phase == 1 {
            "Box confirmed. Entry is on the home straight.".into()
        } else if phase == 4 && compound == 1 {
            "Wets fitted. Use the grip on exit.".into()
        } else if wet > 0.50 && compound == 0 && lap < 3 {
            "Box for wets. The next sectors are filling up.".into()
        } else if gain > 0.25 {
            format!("Closing at {:.1} seconds per sector. Keep pushing.", gain)
        } else if deficit > 0.15 {
            format!("Gap ahead {:.1} seconds.", deficit)
        } else if lap == 3 {
            "Last lap. Bring it home.".into()
        } else if wet > 0.24 {
            "Water on the racing line. Be smooth.".into()
        } else {
            "Track clear. Tires coming up.".into()
        };
        Ok(msg)
    }
    pub fn diary_matches(&mut self, query: &str, note: &str, lap: i32) -> Result<bool, String> {
        let text = note.to_lowercase();
        for tok in query.to_lowercase().split_whitespace() {
            if let Some(rest) = tok.strip_prefix("lap:") {
                if rest.parse::<i32>().ok() != Some(lap) {
                    return Ok(false);
                }
            } else if tok == "pit" {
                if !["pit", "servicing", "fitted", "rejoined"]
                    .iter()
                    .any(|k| text.contains(k))
                {
                    return Ok(false);
                }
            } else if !text.contains(tok) {
                return Ok(false);
            }
        }
        Ok(true)
    }
    pub fn run_bash_drill(&self, surface: &str) -> Result<DrillPreset, String> {
        let water = match surface {
            "dry" => 0.0,
            "wet" => 0.75,
            _ => return Err("Unsupported drill surface".into()),
        };
        Ok(DrillPreset {
            station: 42.0,
            speed: 320.0,
            lateral: -81.0,
            tire: "slick".into(),
            water,
        })
    }
    pub fn validate_season_fsharp(&self, json: &str) -> Result<String, String> {
        let v: serde_json::Value = serde_json::from_str(json).map_err(|e| e.to_string())?;
        Ok(v.to_string())
    }
    pub fn compare_laps_dart(&self, request_json: &str) -> Result<DartComparison, String> {
        let req: serde_json::Value =
            serde_json::from_str(request_json).map_err(|e| e.to_string())?;
        let d = req["distance"].as_i64().unwrap_or(50) as f64;
        let w = req["width"].as_f64().unwrap_or(440.0);
        Ok(DartComparison {
            readout: format!("{:.0}% distance", d),
            cursor_x: d * w / 100.0,
            series: Vec::new(),
        })
    }
    pub fn format_cobol_row(
        &self,
        rank: i32,
        driver: &str,
        total_cs: i64,
        best_cs: i64,
    ) -> Result<String, String> {
        Ok(crate::interpreters::eval_cobol_row(
            rank, driver, total_cs, best_cs,
        ))
    }
    pub fn run_r_consistency(&self, values: &[f64]) -> Result<(usize, f64, f64), String> {
        Ok(crate::interpreters::eval_r_consistency(values))
    }
}
