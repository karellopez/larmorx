# SPDX-License-Identifier: Apache-2.0
"""The methods in words, with their references: for the part of an article that says how the images were processed.

Written from what the run's record and its files say was done, and by which program; free to be copied as it is. Of a folder another program
made, only its name and version are known here: that program's own text is the one to use.
"""

from __future__ import annotations

from collections.abc import Mapping, Sequence
from dataclasses import dataclass, field
from typing import Any

__all__ = ["REFERENCES", "Text", "methods"]

#: Authors, year, title, journal, identifier.
REFERENCES: dict[str, str] = {
    "fmriprep": "Esteban O, Markiewicz CJ, Blair RW, et al. (2019). fMRIPrep: a robust preprocessing pipeline for functional MRI. Nature Methods 16:111-116. doi:10.1038/s41592-018-0235-4",
    "ants": "Avants BB, Epstein CL, Grossman M, Gee JC (2008). Symmetric diffeomorphic image registration with cross-correlation. Medical Image Analysis 12:26-41. doi:10.1016/j.media.2007.06.004",
    "n4": "Tustison NJ, Avants BB, Cook PA, et al. (2010). N4ITK: improved N3 bias correction. IEEE Transactions on Medical Imaging 29:1310-1320. doi:10.1109/TMI.2010.2046908",
    "fast": "Zhang Y, Brady M, Smith S (2001). Segmentation of brain MR images through a hidden Markov random field model and the expectation-maximization algorithm. IEEE Transactions on Medical Imaging 20:45-57. doi:10.1109/42.906424",
    "freesurfer": "Dale AM, Fischl B, Sereno MI (1999). Cortical surface-based analysis: I. Segmentation and surface reconstruction. NeuroImage 9:179-194. doi:10.1006/nimg.1998.0395",
    "mindboggle": "Klein A, Ghosh SS, Bao FS, et al. (2017). Mindboggling morphometry of human brains. PLoS Computational Biology 13:e1005350. doi:10.1371/journal.pcbi.1005350",
    "MNI152NLin2009cAsym": "Fonov V, Evans A, McKinstry R, Almli C, Collins D (2009). Unbiased nonlinear average age-appropriate brain templates from birth to adulthood. NeuroImage 47(Suppl 1):S102. doi:10.1016/S1053-8119(09)70884-5",
    "MNI152NLin6Asym": "Evans A, Janke A, Collins D, Baillet S (2012). Brain templates and atlases. NeuroImage 62:911-922. doi:10.1016/j.neuroimage.2012.01.024",
    "templateflow": "Ciric R, Thompson WH, Lorenz R, et al. (2022). TemplateFlow: FAIR-sharing of multi-scale, multi-species brain models. Nature Methods 19:1568-1571. doi:10.1038/s41592-022-01681-2",
    "mcflirt": "Jenkinson M, Bannister P, Brady M, Smith S (2002). Improved optimization for the robust and accurate linear registration and motion correction of brain images. NeuroImage 17:825-841. doi:10.1006/nimg.2002.1132",
    "afni": "Cox RW, Hyde JS (1997). Software tools for analysis and visualization of fMRI data. NMR in Biomedicine 10:171-178. doi:10.1002/(SICI)1099-1492(199706/08)10:4/5<171::AID-NBM453>3.0.CO;2-L",
    "topup": "Andersson JLR, Skare S, Ashburner J (2003). How to correct susceptibility distortions in spin-echo echo-planar images: application to diffusion tensor imaging. NeuroImage 20:870-888. doi:10.1016/S1053-8119(03)00336-7",
    "bbr": "Greve DN, Fischl B (2009). Accurate and robust brain image alignment using boundary-based registration. NeuroImage 48:63-72. doi:10.1016/j.neuroimage.2009.06.060",
    "fd": "Power JD, Mitra A, Laumann TO, et al. (2014). Methods to detect, characterize, and remove motion artifact in resting state fMRI. NeuroImage 84:320-341. doi:10.1016/j.neuroimage.2013.08.048",
    "compcor": "Behzadi Y, Restom K, Liau J, Liu TT (2007). A component based noise correction method (CompCor) for BOLD and perfusion based fMRI. NeuroImage 37:90-101. doi:10.1016/j.neuroimage.2007.04.042",
    "crown": "Patriat R, Reynolds RC, Birn RM (2017). An improved model of motion-related signal changes in fMRI. NeuroImage 144:74-82. doi:10.1016/j.neuroimage.2016.08.051",
    "expansion": "Satterthwaite TD, Elliott MA, Gerraty RT, et al. (2013). An improved framework for confound regression and filtering for control of motion artifact in the preprocessing of resting-state functional connectivity data. NeuroImage 64:240-256. doi:10.1016/j.neuroimage.2012.08.052",
    "hcp": "Glasser MF, Sotiropoulos SN, Wilson JA, et al. (2013). The minimal preprocessing pipelines for the Human Connectome Project. NeuroImage 80:105-124. doi:10.1016/j.neuroimage.2013.04.127",
    "tedana": "DuPre E, Salo T, Ahmed Z, et al. (2021). TE-dependent analysis of multi-echo fMRI with tedana. Journal of Open Source Software 6:3669. doi:10.21105/joss.03669",
}  # fmt: skip


@dataclass
class Text:
    """Paragraphs with a title each, and the references in the order they are first named (``[1]``)."""

    parts: list[tuple[str, str]] = field(default_factory=list)
    used: list[str] = field(default_factory=list)

    def cite(self, *keys: str) -> str:
        for k in keys:
            if k in REFERENCES and k not in self.used:
                self.used.append(k)
        return " [" + ", ".join(str(self.used.index(k) + 1) for k in keys if k in self.used) + "]"

    @property
    def references(self) -> list[str]:
        return [REFERENCES[k] for k in self.used]


def _list(words: Sequence[str]) -> str:
    return words[0] if len(words) == 1 else ", ".join(words[:-1]) + " and " + words[-1]


def _ports(tools: Mapping[str, str], *names: str) -> str:
    """``mcflirt (clean room)``: the programs of ``names`` that ran, each with its port."""
    return _list([f"{n} ({tools[n].replace('-', ' ')})" if tools[n] != "port" else n for n in names if n in tools] or [names[0]])  # fmt: skip


def methods(doc: Mapping[str, Any], record: Mapping[str, Any], dataset: Mapping[str, Any], tools: Mapping[str, str]) -> Text:  # fmt: skip
    """The text. ``record``: larmorprepx's of the run (empty: another program's folder); ``tools``: each program that made a file and its port."""
    t = Text()
    if not record:
        made = (dataset.get("GeneratedBy") or [{}])[0]
        who = " ".join(str(made[k]) for k in ("Name", "Version") if made.get(k)) or "another program"  # fmt: skip
        t.parts.append(("", f"These images were processed by {who}, whose own text of methods belongs in an article (fMRIPrep writes it to logs/CITATION.md). This page was made from its output by larmorprepx {doc['report']}."))  # fmt: skip
        return t
    settings = record.get("Settings", {})
    mode = "the known errors of the original programs corrected" if settings.get("upstream_defects") == "fix" else "the original programs' errors kept"  # fmt: skip
    t.parts.append(("", f"The images were preprocessed with larmorprepx {record.get('Version')}, which follows the steps of fMRIPrep{t.cite('fmriprep')} with the programs of larmorx (reimplementations of ANTs, FSL, AFNI, FreeSurfer and Connectome Workbench; {mode}; random seed {settings.get('random_seed', 0)})."))  # fmt: skip
    about, a = record.get("Anatomy", {}), []
    n = len(record.get("Inputs", {}).get("t1w", [])) or 1
    a.append(f"{'The T1-weighted image was' if n == 1 else f'The {n} T1-weighted images were'} denoised{' and averaged' if n > 1 else ''} and corrected for intensity non-uniformity with N4BiasFieldCorrection{t.cite('n4')}.")  # fmt: skip
    a.append(f"The brain was extracted by registration to the OASIS30ANTs template with antsRegistration{t.cite('ants')} and tissue classification with Atropos.")  # fmt: skip
    if doc.get("surfaces"):
        source = "reconstructed with recon-all" if any(s["Name"] == "reconall" for s in record.get("Stages", [])) else "taken from a finished FreeSurfer reconstruction"  # fmt: skip
        a.append(f"The cortical surfaces were {source}{t.cite('freesurfer')}, and the brain mask was refined with them{t.cite('mindboggle')}.")  # fmt: skip
    a.append(f"Grey matter, white matter and cerebrospinal fluid were segmented with {_ports(tools, 'fast')}{t.cite('fast')}.")  # fmt: skip
    spaces = list(dict.fromkeys(e["template"] for e in doc.get("template", [])))
    if spaces:
        a.append(f"The T1w was registered to {_list(spaces)}{t.cite(*[s for s in spaces if s in REFERENCES], 'templateflow')} by nonlinear registration with antsRegistration.")  # fmt: skip
    t.parts.append(("Anatomy", " ".join(a)))
    kinds = about.get("FieldMaps", {})
    if kinds:
        words = {
            "PHASEDIFF": "a phase-difference image", "PHASES": "two phase images", "MAPPED": "a measured field", "PEPOLAR": "images of opposite phase encoding",
            "ANAT": "a registration of the run to the T1w",
        }  # fmt: skip
        found = [words.get(k, k) for k in dict.fromkeys(kinds.values())]
        more = f", unwrapped with {_ports(tools, 'prelude')}" if "prelude" in tools else ""
        more += f", with {_ports(tools, 'topup')}{t.cite('topup')}" if "topup" in tools else ""
        t.parts.append(("Field maps", f"{len(kinds)} field map{'s were' if len(kinds) > 1 else ' was'} estimated from {_list(found)}{more}."))  # fmt: skip
    runs = record.get("Runs", {})
    if doc["runs"]:
        b = [f"For each of the {len(doc['runs'])} functional runs a reference volume was made, and head motion was estimated with {_ports(tools, 'mcflirt')}{t.cite('mcflirt')}."]  # fmt: skip
        if any(r.get("SliceTimingCorrected") for r in runs.values()):
            b.append(f"Slices were corrected for their acquisition times with 3dTshift{t.cite('afni')}.")  # fmt: skip
        if any(r.get("FieldMap") for r in runs.values()):
            b.append("The field map was registered to the reference volume, and the distortion along the phase-encoding direction was corrected.")  # fmt: skip
        ways = list(dict.fromkeys(str(r.get("Registration", {}).get("Program")) for r in runs.values())) or ["bbregister"]  # fmt: skip
        free = sorted({r["Registration"]["DegreesOfFreedom"] for r in runs.values() if r.get("Registration", {}).get("DegreesOfFreedom")})  # fmt: skip
        words = f" ({_list([str(d) for d in free])} degrees of freedom)" if free else ""
        b.append(f"The reference was registered to the T1w with {_ports(tools, *ways)}{t.cite('bbr')}{words}.")  # fmt: skip
        if "t2smap" in tools:
            b.append(f"Several echoes were combined, weighted by T2*, with {_ports(tools, 't2smap')}{t.cite('tedana')}.")  # fmt: skip
        b.append("Motion, distortion and the registrations were applied in one interpolation (cubic spline).")  # fmt: skip
        if any(r.get("signals") for r in doc["runs"]):
            b.append(f"Confounding signals were computed: framewise displacement and DVARS{t.cite('fd')}, the mean signals of the brain, the white matter and the fluid, components of the noise from anatomical and temporal masks (aCompCor, tCompCor{t.cite('compcor')}) and from the rim around the brain{t.cite('crown')}, and the derivatives and squares of the motion and mean signals{t.cite('expansion')}.")  # fmt: skip
        if any(
            "fsLR" in str(s.get("Name")) or s.get("Name") == "gray"
            for s in record.get("Stages", [])
        ):
            b.append(f"The runs were also written on the fsLR surface and in the structures below the cortex{t.cite('hcp')}.")  # fmt: skip
        t.parts.append(("Functional images", " ".join(b)))
    return t
