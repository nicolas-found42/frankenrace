module Season

open Fable.Core
open Fable.Core.JsInterop

[<Emit("JSON.parse($0)")>]
let parse (text:string): obj = jsNative
[<Emit("JSON.stringify($0)")>]
let encode (value:obj): string = jsNative
[<Emit("Array.isArray($0)")>]
let isArray (value:obj): bool = jsNative
[<Emit("$0 != null && typeof $0 === 'object' && !Array.isArray($0)")>]
let isRecord (value:obj): bool = jsNative
[<Emit("typeof $0 === 'string'")>]
let isText (value:obj): bool = jsNative

[<Emit("typeof $0 === 'number' && Number.isFinite($0) && $0 >= $1 && $0 <= $2 && (!$3 || Number.isInteger($0))")>]
let inRange (v:obj) (lo:float) (hi:float) (integer:bool): bool = jsNative

[<Emit("$0[$1]")>]
let at (v:obj array) (i:int):obj = jsNative

let validate (text:string) =
    if text.Length > 1048576 then failwith "Save exceeds 1 MB."
    let doc = parse text
    if not (isRecord doc) then failwith "Expected a season record."
    let rawVersion:obj = doc?version
    if not (rawVersion = box 1 || rawVersion = box 2) then failwith "Unknown season format."
    let version: int = doc?version
    let raw: obj =
        match version with
        | 1 -> doc?races
        | 2 -> doc?rounds
        | _ -> failwith "Unknown season format."
    if not (isArray raw) then failwith "Missing round list."
    let rows: obj array = unbox raw
    if rows.Length > 1000 then failwith "Too many rounds."
    let validName s = s = "YOU" || s = "VOLT" || s = "APEX" || s = "NOVA"
    let clean = rows |> Array.map (fun row ->
        let order:obj = if version = 1 then row elif isRecord row then row?order else null
        if not (isArray order) then failwith "Missing finishing order."
        let names: string array = unbox order
        if names.Length <> 4 || not (names |> Array.forall (fun n -> isText (box n) && validName n)) || (Array.distinct names).Length <> 4 then
            failwith "Each round needs all four drivers exactly once."
        let rawSamples: obj = if version = 2 then row?samples else null
        let values:obj array =
            if isNull rawSamples then [||]
            elif isArray rawSamples then unbox rawSamples
            else failwith "Invalid sector history."
        if values.Length > 240 then failwith "Round sector history is too large."
        values |> Array.iter (fun sample ->
            if not (isArray sample) then failwith "Invalid sector sample."
            let v:obj array = unbox sample
            if v.Length <> 4 || not (isText (at v 0) && validName (unbox (at v 0)) && inRange (at v 1) 1. 6. true && inRange (at v 2) 0. 2. true && inRange (at v 3) 0. 36000. false) then
                failwith "Invalid sector observation.")
        createObj ["order" ==> names; "samples" ==> values])
    createObj ["version" ==> 2; "rounds" ==> clean] |> encode
