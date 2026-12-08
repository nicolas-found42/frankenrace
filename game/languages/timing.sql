-- schema
CREATE TABLE splits (
    driver TEXT NOT NULL, lap INTEGER NOT NULL, sector INTEGER NOT NULL,
    elapsed REAL NOT NULL, duration REAL NOT NULL, position INTEGER NOT NULL,
    PRIMARY KEY (driver, lap, sector)
);
-- insert
INSERT INTO splits VALUES (?, ?, ?, ?, ?, ?);
-- tower
WITH recorded AS (
    SELECT *, ROW_NUMBER() OVER (PARTITION BY driver ORDER BY lap DESC, sector DESC) AS recency
    FROM splits
)
SELECT driver, lap, sector, elapsed, duration FROM recorded WHERE recency = 1
ORDER BY lap DESC, sector DESC, elapsed, driver;
-- gain
WITH previous AS (
    SELECT driver, lap, sector, duration,
           LAG(duration) OVER (PARTITION BY driver, sector ORDER BY lap) AS prior
    FROM splits
)
SELECT driver, lap, sector, prior-duration AS gain FROM previous
WHERE sector=2 AND prior>duration ORDER BY gain DESC, lap, driver LIMIT 1;
-- leader
WITH times AS (
    SELECT driver, lap, elapsed,
           ROW_NUMBER() OVER (PARTITION BY lap ORDER BY elapsed, driver) AS pos
    FROM splits WHERE sector=6
)
SELECT lap, driver FROM times WHERE pos=1 ORDER BY lap;
