module Season

open System
open System.Collections.Generic
open System.IO
open System.Text
open System.Text.Json

let private validDrivers = HashSet<string>([| "YOU"; "VOLT"; "APEX"; "NOVA" |])

let private parseSample (elem: JsonElement) =
    if elem.ValueKind <> JsonValueKind.Array || elem.GetArrayLength() <> 4 then
        failwith "Invalid sector sample."
    let driver =
        let e = elem[0]
        if e.ValueKind <> JsonValueKind.String then failwith "Invalid sector observation."
        let s = e.GetString()
        if not (validDrivers.Contains(s)) then failwith "Invalid sector observation."
        s
    let sector =
        let e = elem[1]
        if e.ValueKind <> JsonValueKind.Number then failwith "Invalid sector observation."
        let mutable n = 0
        if not (e.TryGetInt32(&n)) || n < 1 || n > 6 then failwith "Invalid sector observation."
        n
    let condition =
        let e = elem[2]
        if e.ValueKind <> JsonValueKind.Number then failwith "Invalid sector observation."
        let mutable n = 0
        if not (e.TryGetInt32(&n)) || n < 0 || n > 2 then failwith "Invalid sector observation."
        n
    let seconds =
        let e = elem[3]
        if e.ValueKind <> JsonValueKind.Number then failwith "Invalid sector observation."
        let v = e.GetDouble()
        if not (Double.IsFinite(v)) || v < 0.0 || v > 36000.0 then failwith "Invalid sector observation."
        v
    (driver, sector, condition, seconds)

let validate (text: string) : string =
    if Encoding.UTF8.GetByteCount(text) > 1048576 then
        failwith "Save exceeds 1 MB."
    use doc = JsonDocument.Parse(text)
    let root = doc.RootElement
    if root.ValueKind <> JsonValueKind.Object then
        failwith "Expected a season record."
    let mutable vElem = Unchecked.defaultof<JsonElement>
    if not (root.TryGetProperty("version", &vElem)) || vElem.ValueKind <> JsonValueKind.Number then
        failwith "Unknown season format."
    let mutable version = 0
    if not (vElem.TryGetInt32(&version)) || (version <> 1 && version <> 2) then
        failwith "Unknown season format."
    let listKey = if version = 1 then "races" else "rounds"
    let mutable raw = Unchecked.defaultof<JsonElement>
    if not (root.TryGetProperty(listKey, &raw)) || raw.ValueKind <> JsonValueKind.Array then
        failwith "Missing round list."
    if raw.GetArrayLength() > 1000 then
        failwith "Too many rounds."

    use ms = new MemoryStream()
    use writer = new Utf8JsonWriter(ms)
    writer.WriteStartObject()
    writer.WriteNumber("version", 2)
    writer.WritePropertyName("rounds")
    writer.WriteStartArray()

    for row in raw.EnumerateArray() do
        let orderElem =
            if version = 1 then row
            elif row.ValueKind = JsonValueKind.Object then
                let mutable o = Unchecked.defaultof<JsonElement>
                if row.TryGetProperty("order", &o) then o else failwith "Missing finishing order."
            else failwith "Missing finishing order."
        if orderElem.ValueKind <> JsonValueKind.Array || orderElem.GetArrayLength() <> 4 then
            failwith "Each round needs all four drivers exactly once."
        let seen = HashSet<string>()
        let names = ResizeArray<string>(4)
        for n in orderElem.EnumerateArray() do
            if n.ValueKind <> JsonValueKind.String then
                failwith "Each round needs all four drivers exactly once."
            let s = n.GetString()
            if not (validDrivers.Contains(s)) || not (seen.Add(s)) then
                failwith "Each round needs all four drivers exactly once."
            names.Add(s)

        let samples = ResizeArray<string * int * int * float>()
        if version = 2 then
            let mutable sElem = Unchecked.defaultof<JsonElement>
            if row.TryGetProperty("samples", &sElem) && sElem.ValueKind <> JsonValueKind.Null then
                if sElem.ValueKind <> JsonValueKind.Array then
                    failwith "Invalid sector history."
                if sElem.GetArrayLength() > 240 then
                    failwith "Round sector history is too large."
                for item in sElem.EnumerateArray() do
                    samples.Add(parseSample item)

        writer.WriteStartObject()
        writer.WritePropertyName("order")
        writer.WriteStartArray()
        for name in names do writer.WriteStringValue(name)
        writer.WriteEndArray()
        writer.WritePropertyName("samples")
        writer.WriteStartArray()
        for (d, sec, cond, t) in samples do
            writer.WriteStartArray()
            writer.WriteStringValue(d)
            writer.WriteNumberValue(sec)
            writer.WriteNumberValue(cond)
            writer.WriteNumberValue(t)
            writer.WriteEndArray()
        writer.WriteEndArray()
        writer.WriteEndObject()

    writer.WriteEndArray()
    writer.WriteEndObject()
    writer.Flush()
    Encoding.UTF8.GetString(ms.ToArray())

[<EntryPoint>]
let main _argv =
    try
        let input = Console.In.ReadToEnd()
        Console.Write(validate input)
        0
    with ex ->
        Console.Error.Write(ex.Message)
        1
