import json, struct, sys
def frame(codec, ch, sr, seq, play, fs, payload, magic=b"CDNC", ver=1, reserved=0, payload_len=None):
    pl = len(payload) if payload_len is None else payload_len
    return magic + struct.pack("<BBBBIIQHH", ver, codec, ch, reserved, sr, seq, play, fs, pl) + payload
def pcm(samples): return struct.pack("<%dh" % len(samples), *samples)
def hdr(codec, ch, sr, seq, play, fs): return dict(codec=codec, channels=ch, sample_rate=sr, seq=seq, play_at_us=play, frame_samples=fs)
p1 = pcm([1, -1, 32767, -32768])
v1 = frame(0, 2, 48000, 7, 1234567, 2, p1)
pinned = "43444e430100020080bb00000700000087d6120000000000020008000100ffffff7f0080"
assert v1.hex() == pinned, v1.hex()
p2 = pcm([0, 0]); p3 = bytes([1, 2, 3])
valid = [
  dict(name="pcm16_two_samples", hex=v1.hex(), decode_only=False, header=hdr(0,2,48000,7,1234567,2), payload_hex=p1.hex()),
  dict(name="seq_max_safe_timestamp", hex=frame(0,2,48000,4294967295,9007199254740991,1,p2).hex(), decode_only=False, header=hdr(0,2,48000,4294967295,9007199254740991,1), payload_hex=p2.hex()),
  dict(name="opus_payload_not_size_checked", hex=frame(1,2,48000,1,20000,960,p3).hex(), decode_only=False, header=hdr(1,2,48000,1,20000,960), payload_hex=p3.hex()),
  dict(name="reserved_byte_ignored", hex=frame(0,2,48000,7,1234567,2,p1,reserved=0xff).hex(), decode_only=True, header=hdr(0,2,48000,7,1234567,2), payload_hex=p1.hex()),
]
invalid = [
  dict(name="too_short", hex=v1[:27].hex(), error="too_short"),
  dict(name="bad_magic", hex=frame(0,2,48000,7,1234567,2,p1,magic=b"MSPK").hex(), error="bad_magic"),
  dict(name="unsupported_version", hex=frame(0,2,48000,7,1234567,2,p1,ver=2).hex(), error="unsupported_version"),
  dict(name="unsupported_codec", hex=frame(2,2,48000,7,1234567,2,p1).hex(), error="unsupported_codec"),
  dict(name="length_mismatch", hex=frame(0,2,48000,7,1234567,2,p1[:6],payload_len=8).hex(), error="length_mismatch"),
  dict(name="pcm_size_mismatch", hex=frame(0,2,48000,7,1234567,3,p1).hex(), error="pcm_size_mismatch"),
  dict(name="timestamp_out_of_range", hex=frame(0,2,48000,7,9007199254740992,2,p1).hex(), error="timestamp_out_of_range"),
]
out = {"_comment": "CDNC v1 frame test vectors. Read by crates/protocol/tests and web/receiver/test. Generated independently of both decoders; see docs/protocol.md.", "valid": valid, "invalid": invalid}
open(sys.argv[1], "w", newline="\n").write(json.dumps(out, indent=2) + "\n")
print("ok", len(valid), len(invalid))
