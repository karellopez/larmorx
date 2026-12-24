// SPDX-License-Identifier: Apache-2.0
// What FreeSurfer gets from dcm2niix for the series of one file: calls the wrapper's functions by name and
// prints their results (scripts/build_dcm2niix_oracle.sh builds it, the port's side is
// crates/larmorx-dcm2niix/examples/freesurfer_series.rs).
//
//     series_dump <DICOM file> [<the wrapper's options, e.g. m=n,v=1>]
#include <cstdint>
#include <cstdio>
#include <cstring>
#include <string>

#include "dcm2niix_fswrapper.h"

static uint64_t mixed(const unsigned char *bytes, size_t n) {
	uint64_t h = 0xcbf29ce484222325ULL ^ n;
	for (size_t i = 0; i < n; i += 8) {
		uint64_t word = 0;
		memcpy(&word, bytes + i, n - i < 8 ? n - i : 8);
		h = (h ^ word) * 0x9e3779b97f4a7c15ULL;
		h ^= h >> 29;
	}
	return h;
}

int main(int argc, char **argv) {
	std::string file = argv[1], folder = file.substr(0, file.rfind('/'));
	dcm2niix_fswrapper::setOpts(folder.c_str(), argc > 2 ? argv[2] : NULL);
#ifdef FREESURFER_COPY
	int status = dcm2niix_fswrapper::dcm2NiiOneSeries(file.c_str(), true);
#else
	int status = dcm2niix_fswrapper::dcm2NiiOneSeries(file.c_str());
#endif
	printf("@ status %d\n", status);
	for (const MRIFSSTRUCT &s : *dcm2niix_fswrapper::getMrifsStructVector()) {
		printf("@ file %s\n@ endings %s\n@ header ", s.dicomfile, s.namePostFixes);
		const unsigned char *h = (const unsigned char *)&s.hdr0;
		for (int i = 0; i < 348; i++)
			printf("%02x", h[i]);
		printf("\n@ voxels %zu %016llx\n", s.imgsz, (unsigned long long)mixed(s.imgM, s.imgsz));
		for (int i = 0; s.tdti && i < s.numDti; i++) {
			uint32_t v[4];
			memcpy(v, s.tdti[i].V, sizeof(v));
			printf("@ direction %08x %08x %08x %08x\n", v[0], v[1], v[2], v[3]);
		}
	}
	return 0;
}
