//! Native SQLite timing database executing `languages/sql/timing.sql` verbatim.

use std::collections::HashMap;
use std::path::Path;

#[derive(Debug, Clone)]
pub struct TowerRow {
    pub driver: String,
    pub lap: i32,
    pub sector: i32,
    pub elapsed: f64,
    pub duration: f64,
}

#[derive(Debug, Clone)]
pub struct GainRow {
    pub driver: String,
    pub lap: i32,
    pub sector: i32,
    pub gain: f64,
}

#[derive(Debug, Clone)]
pub struct LeaderRow {
    pub lap: i32,
    pub driver: String,
}

pub fn parse_sql_queries(source: &str) -> HashMap<String, String> {
    let mut map = HashMap::new();
    let mut current: Option<String> = None;
    let mut buf = String::new();
    for line in source.lines() {
        if let Some(name) = line.strip_prefix("-- ") {
            if let Some(key) = current.take() {
                map.insert(key, buf.trim().to_string());
                buf.clear();
            }
            current = Some(name.trim().to_string());
        } else if current.is_some() {
            buf.push_str(line);
            buf.push('\n');
        }
    }
    if let Some(key) = current {
        map.insert(key, buf.trim().to_string());
    }
    map
}

#[cfg(not(target_arch = "wasm32"))]
pub struct TimingDb {
    conn: rusqlite::Connection,
    queries: HashMap<String, String>,
}

#[cfg(not(target_arch = "wasm32"))]
impl TimingDb {
    pub fn open_in_memory(sql_source: &str) -> Result<Self, String> {
        let conn = rusqlite::Connection::open_in_memory().map_err(|e| e.to_string())?;
        Self::init(conn, sql_source)
    }

    pub fn open_file(path: &Path, sql_source: &str) -> Result<Self, String> {
        if let Some(parent) = path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        let conn = rusqlite::Connection::open(path).map_err(|e| e.to_string())?;
        Self::init(conn, sql_source)
    }

    fn init(conn: rusqlite::Connection, sql_source: &str) -> Result<Self, String> {
        let queries = parse_sql_queries(sql_source);
        conn.execute("DROP TABLE IF EXISTS splits", [])
            .map_err(|e| e.to_string())?;
        conn.execute_batch(
            queries
                .get("schema")
                .ok_or("missing -- schema in timing.sql")?,
        )
        .map_err(|e| e.to_string())?;
        Ok(Self { conn, queries })
    }

    pub fn clear(&self) -> Result<(), String> {
        self.conn
            .execute("DELETE FROM splits", [])
            .map_err(|e| e.to_string())?;
        Ok(())
    }

    pub fn insert_split(
        &self,
        driver: &str,
        lap: i32,
        sector: i32,
        elapsed: f64,
        duration: f64,
        position: i32,
    ) -> Result<(), String> {
        let sql = self.queries.get("insert").ok_or("missing -- insert")?;
        self.conn
            .execute(
                sql,
                rusqlite::params![driver, lap, sector, elapsed, duration, position],
            )
            .map_err(|e| e.to_string())?;
        Ok(())
    }

    pub fn query_tower(&self) -> Result<Vec<TowerRow>, String> {
        let sql = self.queries.get("tower").ok_or("missing -- tower")?;
        let mut stmt = self.conn.prepare(sql).map_err(|e| e.to_string())?;
        let rows = stmt
            .query_map([], |row| {
                Ok(TowerRow {
                    driver: row.get(0)?,
                    lap: row.get(1)?,
                    sector: row.get(2)?,
                    elapsed: row.get(3)?,
                    duration: row.get(4)?,
                })
            })
            .map_err(|e| e.to_string())?;
        rows.collect::<Result<Vec<_>, _>>()
            .map_err(|e| e.to_string())
    }

    pub fn query_gains(&self) -> Result<Vec<GainRow>, String> {
        let sql = self.queries.get("gain").ok_or("missing -- gain")?;
        let mut stmt = self.conn.prepare(sql).map_err(|e| e.to_string())?;
        let rows = stmt
            .query_map([], |row| {
                Ok(GainRow {
                    driver: row.get(0)?,
                    lap: row.get(1)?,
                    sector: row.get(2)?,
                    gain: row.get(3)?,
                })
            })
            .map_err(|e| e.to_string())?;
        rows.collect::<Result<Vec<_>, _>>()
            .map_err(|e| e.to_string())
    }

    pub fn query_leaders(&self) -> Result<Vec<LeaderRow>, String> {
        let sql = self.queries.get("leader").ok_or("missing -- leader")?;
        let mut stmt = self.conn.prepare(sql).map_err(|e| e.to_string())?;
        let rows = stmt
            .query_map([], |row| {
                Ok(LeaderRow {
                    lap: row.get(0)?,
                    driver: row.get(1)?,
                })
            })
            .map_err(|e| e.to_string())?;
        rows.collect::<Result<Vec<_>, _>>()
            .map_err(|e| e.to_string())
    }
}

#[cfg(target_arch = "wasm32")]
pub struct TimingDb {
    rows: std::cell::RefCell<Vec<(String, i32, i32, f64, f64, i32)>>,
}

#[cfg(target_arch = "wasm32")]
impl TimingDb {
    pub fn open_in_memory(_sql_source: &str) -> Result<Self, String> {
        Ok(Self {
            rows: std::cell::RefCell::new(Vec::new()),
        })
    }
    pub fn open_file(_path: &Path, sql_source: &str) -> Result<Self, String> {
        Self::open_in_memory(sql_source)
    }
    pub fn clear(&self) -> Result<(), String> {
        self.rows.borrow_mut().clear();
        Ok(())
    }
    pub fn insert_split(
        &self,
        driver: &str,
        lap: i32,
        sector: i32,
        elapsed: f64,
        duration: f64,
        position: i32,
    ) -> Result<(), String> {
        self.rows
            .borrow_mut()
            .push((driver.to_string(), lap, sector, elapsed, duration, position));
        Ok(())
    }
    pub fn query_tower(&self) -> Result<Vec<TowerRow>, String> {
        let mut latest: HashMap<String, TowerRow> = HashMap::new();
        for (driver, lap, sector, elapsed, duration, _) in self.rows.borrow().iter() {
            let entry = latest.entry(driver.clone()).or_insert_with(|| TowerRow {
                driver: driver.clone(),
                lap: *lap,
                sector: *sector,
                elapsed: *elapsed,
                duration: *duration,
            });
            if (*lap, *sector) > (entry.lap, entry.sector) {
                entry.lap = *lap;
                entry.sector = *sector;
                entry.elapsed = *elapsed;
                entry.duration = *duration;
            }
        }
        let mut out: Vec<TowerRow> = latest.into_values().collect();
        out.sort_by(|a, b| {
            b.lap
                .cmp(&a.lap)
                .then(b.sector.cmp(&a.sector))
                .then(a.elapsed.total_cmp(&b.elapsed))
                .then(a.driver.cmp(&b.driver))
        });
        Ok(out)
    }
    pub fn query_gains(&self) -> Result<Vec<GainRow>, String> {
        let mut by_driver: HashMap<String, Vec<(i32, f64)>> = HashMap::new();
        for (driver, lap, sector, _, duration, _) in self.rows.borrow().iter() {
            if *sector == 2 {
                by_driver
                    .entry(driver.clone())
                    .or_default()
                    .push((*lap, *duration));
            }
        }
        let mut best: Vec<GainRow> = Vec::new();
        for (driver, mut items) in by_driver {
            items.sort_by_key(|x| x.0);
            for w in items.windows(2) {
                let gain = w[0].1 - w[1].1;
                if gain > 0.0 {
                    best.push(GainRow {
                        driver: driver.clone(),
                        lap: w[1].0,
                        sector: 2,
                        gain,
                    });
                }
            }
        }
        best.sort_by(|a, b| {
            b.gain
                .total_cmp(&a.gain)
                .then(a.lap.cmp(&b.lap))
                .then(a.driver.cmp(&b.driver))
        });
        best.truncate(1);
        Ok(best)
    }
    pub fn query_leaders(&self) -> Result<Vec<LeaderRow>, String> {
        let mut by_lap: HashMap<i32, Vec<(f64, String)>> = HashMap::new();
        for (driver, lap, sector, elapsed, _, _) in self.rows.borrow().iter() {
            if *sector == 6 {
                by_lap
                    .entry(*lap)
                    .or_default()
                    .push((*elapsed, driver.clone()));
            }
        }
        let mut out: Vec<LeaderRow> = by_lap
            .into_iter()
            .filter_map(|(lap, mut v)| {
                v.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
                v.first().map(|(_, driver)| LeaderRow {
                    lap,
                    driver: driver.clone(),
                })
            })
            .collect();
        out.sort_by_key(|r| r.lap);
        Ok(out)
    }
}
