# lta_convert, option by option

The rows behind this program's line in [freesurfer.md](../freesurfer.md), where the states are explained. The call shown is
the one both programs ran; folders are left out of it. Made by `validation/investigations/completeness/freesurfer.py`; not
edited by hand.

## The call itself (1 of 1)

| Item | In the source | Replica | The call, or what is open | On a whole head | Clean room | How near, or what it says |
|---|---|---|---|---|---|---|
| the call without the options below | lta_convert.cpp | same | `lta_convert --inlta r.lta --outfsl o.mat` | yes: `lta_convert --initk kept-itk.txt --src rawavg.mgz --trg orig.mgz --outlta o.lta` | same |  |

## Options (45 of 45)

| Item | In the source | Replica | The call, or what is open | On a whole head | Clean room | How near, or what it says |
|---|---|---|---|---|---|---|
| `--version` | lta_convert.cpp:928 | same | `lta_convert --version` | yes: `lta_convert --version --inlta r.lta --outfsl o.mat` | same |  |
| `-version` | lta_convert.cpp:928 | same | `lta_convert -version` | yes: `lta_convert -version --inlta r.lta --outfsl o.mat` | same |  |
| `--all-info` | lta_convert.cpp:928 | same | `lta_convert --all-info` | yes: `lta_convert --all-info --inlta r.lta --outfsl o.mat` | same |  |
| `-all-info` | lta_convert.cpp:928 | same | `lta_convert -all-info` | yes: `lta_convert -all-info --inlta r.lta --outfsl o.mat` | same |  |
| `--inlta` (word) | lta_convert.cpp:1115 | same | `lta_convert --inlta r.lta --outfsl o.mat` | yes: `lta_convert --inlta identity.nofile --src rawavg.mgz --trg orig.mgz --outlta o.lta` | same |  |
| `--regheader` | lta_convert.cpp:1122 | same | `lta_convert --regheader --trg obl.mgz --outniftyreg o.nr.txt` | yes | same |  |
| `--infsl` (word) | lta_convert.cpp:1130 | same | `lta_convert --infsl fslrot.mat --src s.nii --trg t.nii --outlta o.lta` | yes: `lta_convert --infsl kept-fsl.mat --src rawavg.mgz --trg orig.mgz --outlta o.lta --invert` | same |  |
| `--inmni` (word) | lta_convert.cpp:1137 | same | `lta_convert --inmni t.xfm --outlta o.lta --src s.mgz --trg t.mgz` | yes | same |  |
| `--inxfm` (word) | lta_convert.cpp:1137 | same | `lta_convert --inxfm t.xfm --src t.mgz --trg s.nii --outras o.ras.txt` | yes: `lta_convert --src orig.mgz --trg mni305.cor.mgz --inxfm talairach.xfm --outlta out.lta --subject fsaverage --ltavox2vox` | same |  |
| `--inreg` (word) | lta_convert.cpp:1144 | same | `lta_convert --inreg r.dat --outlta o.lta --src s.mgz --trg t.mgz` | yes | same |  |
| `--subject` (word) | lta_convert.cpp:1151 | same | `lta_convert --trg s.nii --subject x --src U.MGZ --outvox o.vox.txt --inlta v.lta` | yes: `lta_convert --src orig.mgz --trg mni305.cor.mgz --inxfm talairach.xfm --outlta out.lta --subject fsaverage --ltavox2vox` | same |  |
| `--sqrt` | lta_convert.cpp:1157 | same | `lta_convert --regheader --src d45.mgz --sqrt --outras o.ras.txt` | yes | same |  |
| `--inniftyreg` (word) | lta_convert.cpp:1164 | same | `lta_convert --inniftyreg nr.txt --outlta o.lta --src s.mgz --trg t.mgz` | yes | same |  |
| `--inras` (word) | lta_convert.cpp:1164 | same | `lta_convert --src t.nii --trg d45.mgz --inras nr.txt --outlps o.lps.txt` | yes | same |  |
| `--inniftyreg2d` (word) | lta_convert.cpp:1172 | same | `lta_convert --inniftyreg2d nr.txt --outlta o.lta --src s.mgz --trg t.mgz` | yes | same |  |
| `--initk` (word) | lta_convert.cpp:1180 | same | `lta_convert --initk itk_rn.txt --outlta o.lta --src s.mgz --trg t.mgz` | yes: `lta_convert --initk kept-itk.txt --src rawavg.mgz --trg orig.mgz --outlta o.lta` | same |  |
| `--inlps` (word) | lta_convert.cpp:1180 | same | `lta_convert --inlps itk_r.txt --src s.mgz --trg obl.mgz --outras o.ras.txt` | yes | same |  |
| `--invox` (word) | lta_convert.cpp:1188 | same | `lta_convert --invox voxsing.txt --outlta o.lta --src s.mgz --trg t.mgz` | yes | same |  |
| `--outlta` (word) | lta_convert.cpp:1195 | same | `lta_convert --inlta identity.nofile --outlta o.lta` | yes: `lta_convert --initk kept-itk.txt --src rawavg.mgz --trg orig.mgz --outlta o.lta` | same |  |
| `--outfsl` (word) | lta_convert.cpp:1201 | same | `lta_convert --inlta r.lta --outfsl o.mat` | yes | same |  |
| `--outmni` (word) | lta_convert.cpp:1207 | same | `lta_convert --inmni t.xfm --outmni o.xfm --src s.mgz --trg t.mgz` | yes | same |  |
| `--outreg` (word) | lta_convert.cpp:1213 | same | `lta_convert --inlta r.lta --outreg o.dat` | yes | same |  |
| `--outniftyreg` (word) | lta_convert.cpp:1219 | same | `lta_convert --regheader --trg obl.mgz --outniftyreg o.nr.txt` | yes | same |  |
| `--outras` (word) | lta_convert.cpp:1219 | same | `lta_convert --inlta nogeom.lta --outras o.ras.txt --trg t.nii` | yes | same |  |
| `--outitk` (word) | lta_convert.cpp:1226 | same | `lta_convert --inlta register.lta --outitk x.txt` | yes | same |  |
| `--outlps` (word) | lta_convert.cpp:1226 | same | `lta_convert --src t.nii --trg d45.mgz --inras nr.txt --outlps o.lps.txt` | yes | same |  |
| `--outvox` (word) | lta_convert.cpp:1233 | same | `lta_convert --inlta r.lta --outvox o.vox.txt --src s.mgz --trg t.mgz` | yes | same |  |
| `--src` (word) | lta_convert.cpp:1239 | same | `lta_convert --inlps itk_r.txt --src s.mgz --trg obl.mgz --outras o.ras.txt` | yes: `lta_convert --initk kept-itk.txt --src rawavg.mgz --trg orig.mgz --outlta o.lta` | same |  |
| `--srcconform` | lta_convert.cpp:1245 | same | `lta_convert --src t.nii --inniftyreg nr.txt --srcconform --trg obl.mgz --outlta o.lta` | yes | same |  |
| `--srcconform-dc` | lta_convert.cpp:1250 | same | `lta_convert --inlta identity.nofile --src obl.mgz --trg big.mgz --outlta o.lta --srcconform-dc` | yes | same |  |
| `--srcconform-min` | lta_convert.cpp:1256 | same | `lta_convert --inlps itk_r.txt --src t.mgz --trg bad.mgz --srcconform-min --outras o.ras.txt` | yes | same |  |
| `--srcconform-size` | lta_convert.cpp:1262 | same | `lta_convert --inlta identity.nofile --src d45.mgz --trg bad.mgz --outlta o.lta --srcconform-size 0.5` | yes | same |  |
| `--srcupsample` (int) | lta_convert.cpp:1268 | same | `lta_convert --trg s.mgz --outitk o.itk.txt --src big.mgz --srcupsample 2 -INNIFTYREG2D nr.txt` | yes | same |  |
| `--srcdownsample` (int) | lta_convert.cpp:1275 | same | `lta_convert -initk itk_mo.txt --src U.MGZ --trg obl.mgz --srcdownsample 2 --outitk o.itk.txt` | yes | same |  |
| `--trg` (word) | lta_convert.cpp:1282 | same | `lta_convert --regheader --trg obl.mgz --outniftyreg o.nr.txt` | yes: `lta_convert --initk kept-itk.txt --src rawavg.mgz --trg orig.mgz --outlta o.lta` | same |  |
| `--trgconform` | lta_convert.cpp:1288 | same | `lta_convert --inlta identity.nofile --src d45.mgz --trg bad.mgz --outlta o.lta --trgconform` | yes | same |  |
| `--trgconform-dc` | lta_convert.cpp:1293 | same | `lta_convert --inlta identity.nofile --src s.mgz --trg t.mgz --outlta o.lta --trgconform-dc` | yes | same |  |
| `--trgconform-min` | lta_convert.cpp:1299 | same | `lta_convert --inlta identity.nofile --src obl.mgz --trg big.mgz --outlta o.lta --trgconform-min` | yes | same |  |
| `--trgconform-size` | lta_convert.cpp:1305 | same | `lta_convert --inlta identity.nofile --src obl.mgz --trg big.mgz --outlta o.lta --trgconform-size 1.5 --outitk o.itk.txt` | yes | same |  |
| `--trgupsample` (int) | lta_convert.cpp:1311 | same | `lta_convert --inlta sub/identity.nofile --trgupsample 2 --outniftyreg o.nr.txt --trg t.nii --src d45.mgz` | yes | same |  |
| `--trgdownsample` (int) | lta_convert.cpp:1318 | same | `lta_convert --inlta identity.nofile --src s.mgz --trg t.mgz --outlta o.lta --trgdownsample 5` | yes | same |  |
| `--ltavox2vox` | lta_convert.cpp:1325 | same | `lta_convert --infsl identity.nofile --src s.nii --trg bad.mgz --ltavox2vox -outfsl o.mat` | yes: `lta_convert --src orig.mgz --trg mni305.cor.mgz --inxfm talairach.xfm --outlta out.lta --subject fsaverage --ltavox2vox` | same |  |
| `--ltatkreg` | lta_convert.cpp:1330 | same | `lta_convert --invox voxsing.txt --src t.nii --trg t.nii --ltatkreg --outfsl o.mat` | yes | same |  |
| `--invert` | lta_convert.cpp:1335 | same | `lta_convert --inlta rawavg2orig.lta --outlta orig2rawavg.lta --invert` | yes: `lta_convert --infsl kept-fsl.mat --src rawavg.mgz --trg orig.mgz --outlta o.lta --invert` | same |  |
| `--help` | lta_convert.cpp:1340 | same | `lta_convert --help` (prints and stops) | - | same |  |
