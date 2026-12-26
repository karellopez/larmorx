# SPDX-License-Identifier: Apache-2.0
"""larmorprepx: fMRI preprocessing on top of larmorx (PLAN.md §9).

Needs the ``[prep]`` extra: ``pip install "larmorx[prep]"``. A preview, not ready yet: the anatomy
without surfaces (:mod:`.anatomy`, :mod:`.derivatives`), the field-map stages (:mod:`.fieldmaps`,
:mod:`.estimators`) and the confounds (:mod:`.confounds`) exist as Python functions; the
``larmorprepx`` command says so (:data:`.cli.NOT_READY`). How it is made:
docs/larmorprepx/design.md; how it compares with fMRIPrep: docs/larmorprepx/comparison.md.
"""
