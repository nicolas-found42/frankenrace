# Ford Racing 2 sprite frame qualification

The 1949 Ford Coupe’s sprite is framed by the imported GLB’s geometry across multiple scenes. Its baked image displays the narrower longitudinal extent of the declared default scene. The source-default projected rectangle agrees with the shipped opaque edges within **0.446 px**. One of 35 Ford Racing 2 catalog entries qualifies for the frame correction.

| 1949 production Coupe | Length | Width |
| --- | ---: | ---: |
| Published body dimensions | 4.99872 m | 1.82118 m |
| Visible sprite before correction | 4.89746 m | 1.79578 m |
| Visible sprite after correction | 5.00198 m | 1.83410 m |

The stock Coupe’s production dimensions and the custom movie asset have separate catalog identities. The **1.02134×** uniform correction preserves artwork proportions. It reduces the longitudinal silhouette-center error from 34.3 mm to 0.8 mm relative to the frame center used by the renderer. The shared live and replay path applies the frame to the baked body, shadow and existing lamp placement. Garage sprites, fallback art, physical dimensions and recorded poses retain their existing behavior. [Original Ford specifications, p. 8](https://xr793.com/wp-content/uploads/2016/11/1949-Ford-Full-Line.pdf#page=8) · [Henry Ford production Coupe](https://www.thehenryford.org/collections/artifact/332020)

## Source replay

```sh
python3 -B tools/carmodels/fr2_sprite_frames.py --carmodels ../carmodels
```

The replay uses Python with Pillow, Blender with its bundled NumPy, and the local carmodels dealership exports. The manifest pins the GLB digest, declared scene number and shipped WebP digest for each exact catalog ID. Blender recomputes the original all-import framing. A separate traversal of the GLB’s default scene projects indexed, transformed triangles and excludes source-named shadow and helmet geometry. It compares the projected bounds to the baked image at alpha ≥128. The default command checks both the canonical asset and qualification receipt. Use `--out DIRECTORY` to write regenerated copies to a separate location.

Admission requires same-configuration published dimensions, all four source edges within two pixels of the shipped alpha bounds, baseline length error above 2%, corrected length error at most 0.5% and corrected visible-width error at most 2%. Width and longitudinal centering may worsen by at most 3 mm. The source geometry can include mirrors, wheels and styling. FR2 meshes do not consistently label those parts, so the default-scene width does not establish an independent physical body width. The Ford GT, GT90 and Cobra are held because applying a uniform length correction would miss the active visible-width tolerance. Market or grade proxies and the alternate movie Coupe remain separate cases. [Pinned inputs](source-inputs.json) · [All 35 qualification results](qualification.json) · [Generated frame asset](../../../assets/sprite_frames.json)
