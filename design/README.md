# Emperor artwork

Emperor Lang is an emperor penguin wearing a purple and gold crown. A gold ear patch and an ice-blue edge frame the dark head. The two cuts in the back of the silhouette distinguish the mark at icon size.

![Emperor Lang in his purple and gold crown](mascot.png)

| Use | File | Size |
|---|---|---:|
| Transparent mascot | [Emperor Lang](mascot.png) | 512 × 512 |
| Small transparent icon | [Icon](icon.png) | 64 × 64 |
| Wordmark on a light ground | [Light](light.png) | 1440 × 360 |
| Wordmark on a dark ground | [Dark](dark.png) | 1440 × 360 |

Keep the proportions and clear space. Use the icon when there is no room to read the name. Give a wordmark the accessible name “Emperor”. Describe a standalone illustration by the bird it depicts.

The [rendering source and reproduction notes](relief/README.md) describe how PCP-OS Relief produced the base artwork. The typeface is [Libre Bodoni Regular](https://github.com/KirtusJ/scarlett/blob/af51f0b050501fa47e229d88adc861c35d2f6f41/design-system/modules/type/OFL.txt). The font is a build input and is not included here.

From this directory, run `sh publish.sh` with ImageMagick 7.1.1-43 and a full Git checkout to rebuild the four images. [The script](publish.sh) combines the original Relief artwork at `2734ae2` with [his crown](crown.png) from the [double portrait](https://github.com/KirtusJ/Empress/blob/692c8a4db11d81db765ba0414df52d97c5d63d22/assets/emperor-and-empress.png). Check all five files against the recorded [digests](SHA256SUMS).

```sh
sha256sum --check --strict SHA256SUMS
```

[Project overview](../README.md) · [License](../LICENSE)
