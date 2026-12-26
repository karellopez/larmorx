// SPDX-License-Identifier: Apache-2.0
// Pictures as JPEG 2000 and JPEG-LS codestreams, by the libraries dcm2niix decodes them with
// (scripts/build_dcm2niix_codecs_oracle.sh builds it; made_codecs.py uses it).
//
//   encode j2k|jp2|jls <width> <height> <components> <bits> <signed> <quality> <mode> < samples > codestream
//
// The samples come pixel by pixel, one byte each up to 8 bits, else two (the lowest first).
// j2k, jp2: quality 0: without loss, else the rate (20: a twentieth); mode: bit 0 no colour transform,
// bits 1 to 3 the resolutions less one (0: six), bit 4 tiles of 32 pixels, bit 5 several layers.
// jls: quality: the largest error; mode 0: each colour by itself, 1: by lines, 2: by samples, + 10, 20,
// 30: HP's colour transform 1, 2, 3; + 100: presets of its own.
#include "charls/charls.h"
#include "openjpeg.h"
#include <algorithm>
#include <cstdint>
#include <cstdio>
#include <cstdlib>
#include <cstring>
#include <iterator>
#include <string>
#include <vector>

struct Memory {
	std::vector<unsigned char> data;
	size_t at = 0;
};

static OPJ_SIZE_T put(void *from, OPJ_SIZE_T n, void *user) {
	Memory *m = static_cast<Memory *>(user);
	if (m->at + n > m->data.size())
		m->data.resize(m->at + n);
	memcpy(m->data.data() + m->at, from, n);
	m->at += n;
	return n;
}
static OPJ_OFF_T skip(OPJ_OFF_T n, void *user) {
	Memory *m = static_cast<Memory *>(user);
	m->at += n;
	if (m->at > m->data.size())
		m->data.resize(m->at);
	return n;
}
static OPJ_BOOL seek(OPJ_OFF_T to, void *user) {
	static_cast<Memory *>(user)->at = to;
	return OPJ_TRUE;
}

int main(int argc, char **argv) {
	if (argc != 9)
		return 2;
	const std::string kind = argv[1];
	const int w = atoi(argv[2]), h = atoi(argv[3]), n = atoi(argv[4]), bits = atoi(argv[5]), sign = atoi(argv[6]), quality = atoi(argv[7]), mode = atoi(argv[8]);
	std::vector<unsigned char> in;
	for (int c; (c = getchar()) != EOF;)
		in.push_back(static_cast<unsigned char>(c));
	const int size = bits > 8 ? 2 : 1;
	if (in.size() != static_cast<size_t>(w) * h * n * size)
		return 3;
	if (kind == "jls") {
		JlsParameters p = {};
		p.width = w;
		p.height = h;
		p.components = n;
		p.bitsPerSample = bits;
		p.allowedLossyError = quality;
		p.interleaveMode = static_cast<charls::InterleaveMode>(mode % 10);
		p.colorTransformation = static_cast<charls::ColorTransformation>(mode / 10 % 10);
		if (mode >= 100)
			p.custom = {(1 << bits) - 1, 5, 9, 30, 32};
		std::vector<unsigned char> planes = in;
		if (mode % 10 == 0 && n > 1) // each colour by itself
			for (int c = 0; c < n; c++)
				for (size_t i = 0; i < static_cast<size_t>(w) * h; i++)
					memcpy(&planes[(c * static_cast<size_t>(w) * h + i) * size], &in[(i * n + c) * size], size);
		std::vector<unsigned char> out(in.size() * 2 + 4096);
		size_t written = 0;
		if (JpegLsEncode(out.data(), out.size(), &written, planes.data(), planes.size(), &p, nullptr) != charls::ApiResult::OK)
			return 4;
		fwrite(out.data(), 1, written, stdout);
		return 0;
	}
	opj_cparameters_t p;
	opj_set_default_encoder_parameters(&p);
	p.irreversible = quality > 0;
	p.tcp_numlayers = 1;
	p.tcp_rates[0] = quality;
	p.cp_disto_alloc = 1;
	if (mode & 32) {
		p.tcp_numlayers = 3;
		p.tcp_rates[0] = std::max(quality, 1) * 8;
		p.tcp_rates[1] = std::max(quality, 1) * 3;
		p.tcp_rates[2] = quality;
	}
	p.numresolution = mode >> 1 & 7 ? mode >> 1 & 7 : 6;
	while (p.numresolution > 1 && (1 << (p.numresolution - 1)) > std::min(w, h))
		p.numresolution--;
	if (mode & 16) {
		p.tile_size_on = OPJ_TRUE;
		p.cp_tdx = p.cp_tdy = 32;
	}
	p.tcp_mct = n == 3 && !(mode & 1);
	std::vector<opj_image_cmptparm_t> c(n);
	for (auto &v : c) {
		memset(&v, 0, sizeof v);
		v.dx = v.dy = 1;
		v.w = w;
		v.h = h;
		v.prec = v.bpp = bits;
		v.sgnd = sign;
	}
	opj_image_t *image = opj_image_create(n, c.data(), n == 3 ? OPJ_CLRSPC_SRGB : OPJ_CLRSPC_GRAY);
	image->x1 = w;
	image->y1 = h;
	for (int k = 0; k < n; k++)
		for (size_t i = 0; i < static_cast<size_t>(w) * h; i++) {
			const size_t at = (i * n + k) * size;
			int v = size == 1 ? in[at] : in[at] | in[at + 1] << 8;
			if (sign)
				v = size == 1 ? static_cast<int8_t>(v) : static_cast<int16_t>(v);
			image->comps[k].data[i] = v;
		}
	opj_codec_t *codec = opj_create_compress(kind == "jp2" ? OPJ_CODEC_JP2 : OPJ_CODEC_J2K);
	Memory out;
	opj_stream_t *stream = opj_stream_create(1 << 20, OPJ_FALSE);
	opj_stream_set_user_data(stream, &out, nullptr);
	opj_stream_set_write_function(stream, put);
	opj_stream_set_skip_function(stream, skip);
	opj_stream_set_seek_function(stream, seek);
	if (!opj_setup_encoder(codec, &p, image) || !opj_start_compress(codec, image, stream) || !opj_encode(codec, stream) || !opj_end_compress(codec, stream))
		return 5;
	opj_stream_destroy(stream);
	fwrite(out.data.data(), 1, out.data.size(), stdout);
	return 0;
}
