#!/bin/sh
# Fetches the maps that planets.py builds from (2.7 GB) into assets/planets/download/, skipping those
# already there. Only needed to build the planets again: the app and the tests use what is in git.
# What each map is, and whose: assets/planets/README.md.
cd "$(dirname "$0")/../.." && mkdir -p assets/planets/download && cd assets/planets/download || exit 1
P=https://planetarymaps.usgs.gov/mosaic
A=https://assets.science.nasa.gov/content/dam/science
O=https://archive.stsci.edu/hlsps/opal
M=https://pds-geosciences.wustl.edu/mgs/mgs-m-mola-5-megdr-l3-v1/mgsl_300x/meg016
while read -r url file; do
    [ -f "$file" ] && continue
    echo "$file"
    curl -fsSL --retry 3 -o "$file.part" "$url" && mv "$file.part" "$file" || echo "FAILED $file"
done <<LIST
$P/Mercury_MESSENGER_ClrMosaic_global_665m_v3.tif mercury.tif
$P/Mars_Viking_ClrMosaic_global_925m.tif mars.tif
$P/Io_GalileoSSI-Voyager_Global_Mosaic_ClrMerge_1km.tif io.tif
$P/Europa_Voyager_GalileoSSI_global_mosaic_500m.tif europa.tif
$P/Ganymede_Voyager_GalileoSSI_Global_ClrMosaic_1435m.tif ganymede.tif
$P/Callisto_Voyager_GalileoSSI_global_mosaic_1km.tif callisto.tif
$A/esd/eo/images/bmng/bmng-topography-bathymetry/august/world.topo.bathy.200408.3x21600x10800.jpg earth.jpg
$A/esd/eo/content-feature/bluemarble/images/cloud_combined_2048.tif earth_clouds.tif
$A/cds/svs/a000000/a004700/a004720/lroc_color_16bit_srgb_4k.tif moon.tif
$A/cds/svs/a000000/a004700/a004720/ldem_16.tif moon_height.tif
$A/psd/photojournal/pia/pia07/pia07782/PIA07782.tif jupiter.tif
$A/psd/photojournal/pia/pia11/pia11142/PIA11142.tif saturn_rings.tif
$O/cycle29/saturn/hlsp_opal_hst_wfc3-uvis_saturn-2022a_f395n-f502n-f631n_v1_globalmap.tif saturn.tif
$O/cycle30/uranus/hlsp_opal_hst_wfc3-uvis_uranus-2022a_f467m-f547m-f657n_v1_globalmap.tif uranus.tif
$O/cycle28/neptune/hlsp_opal_hst_wfc3-uvis_neptune-2021a_f467m-f547m-f657n_v1_globalmap.tif neptune.tif
$M/megt90n000eb.img mars_height.img
$M/megt90n000eb.lbl mars_height.lbl
LIST
