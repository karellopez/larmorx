# SPDX-License-Identifier: Apache-2.0
# larmorprepx's schedule for flirt's boundary-based registration, written from the description of
# fMRIPrep's in larmorx's specs/flirt.md (7.1 to 7.4), not from FSL's file. Where the words leave a
# choice, the one that gives FSL's results (validation/investigations/larmorprepx/bbr_schedule.py).
setscale 1 force
setoption costfunction bbr
setoption optimisationtype brent
setoption tolerance 0.0005 0.0005 0.0005 0.02 0.02 0.02 0.002 0.002 0.002 0.001 0.001 0.001
setoption boundguess 1
# far: every 200th voxel of the boundary; the images' own positions, the start, and a grid round both
setoption bbrstep 200
clear US
clear U
setrowqsform US
setrow US 1 0 0 0 0 1 0 0 0 0 1 0 0 0 0 1
measurecost 6 US 0 0 0 0 0 0 rel
gridmeasurecost 6 US -0.07 0.07 0.07 -0.07 0.07 0.07 -0.07 0.07 0.07 -4 4 4 -4 4 4 -4 4 4 abs
sort U
clear UG
copy U UG
clear U
optimise 6 UG:1 0 0 0 0 0 0 rel 8
setoption optimisationtype powell
optimise 6 U:1 0 0 0 0 0 0 rel 8
setoption optimisationtype brent
optimise 6 U:2 0 0 0 0 0 0 rel 4
sort U
clear UN
copy U UN
# near: every second voxel
setoption tolerance 0.0002 0.0002 0.0002 0.02 0.02 0.02 0.002 0.002 0.002 0.001 0.001 0.001
setoption bbrstep 2
clear U
gridmeasurecost 6 UN:1 -0.0017 0.0017 0.0017 -0.0017 0.0017 0.0017 -0.0017 0.0017 0.0017 -0.1 0.1 0.1 -0.1 0.1 0.1 -0.1 0.1 0.1 abs
sort U
clear UF
copy U UF
clear U
optimise 6 UF:1 0 0 0 0 0 0 rel 8
setoption optimisationtype powell
optimise 12 U:1 0 0 0 0 0 0 rel 8
setoption optimisationtype brent
optimise 12 U:2 0 0 0 0 0 0 rel 4
sort U
print U:1
