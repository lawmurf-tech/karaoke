# Models and their licenses

Karaoke Anything's own code is available under [MIT](../LICENSE-MIT) or [Apache-2.0](../LICENSE-APACHE), at your choice. The installer contains a single model, the 90 KB SwiftF0 for live pitch. Every other model is downloaded from its author after you choose it, under its own license. The app shows each license before the download; that list is the authoritative one.

**The default choices are for personal use**, because they include MMS, which does not allow commercial use.

"Used in" names the steps of the slider under Settings > Models: Fastest, Faster, Balanced, Fine and Best. On the processor there are only the first two.

| Task | Model | Used in | License | Commercial use |
|---|---|---|---|---|
| Vocal separation | [HT-Demucs FT](https://github.com/facebookresearch/demucs) | Fastest on the processor | MIT | Yes |
| Vocal separation | [Mel-Band RoFormer (Kim)](https://huggingface.co/KimberleyJSN/melbandroformer), or its [ONNX version](https://huggingface.co/chibifire/mel-band-roformer-onnx) on the processor | Fastest and Faster; on the processor, Faster | MIT | Yes |
| Vocal separation | [BS-RoFormer Leap Xe](https://huggingface.co/pcunwa/BS-Roformer-Leap) | Balanced, Fine, Best | Not stated | Not stated ¹ |
| Lead and backing vocals | [BS-RoFormer Karaoke (anvuew)](https://huggingface.co/anvuew/karaoke_bs_roformer) | All | GPL-3.0 | Yes ² |
| Duets of a man and a woman | [BS-RoFormer Chorus Male-Female (Sucial)](https://huggingface.co/Sucial/Chorus_Male_Female_BS_Roformer) | Optional (GPU) | CC-BY-NC-SA-4.0 | **No** |
| Duets of two similar voices | [MelBand RoFormer Duet](https://huggingface.co/DryPaintMan/MelBandRoformer-Duet) | Optional (GPU) | Not stated | Not stated ¹ |
| Transcription and alignment | [Omnilingual CTC 1B v2](https://github.com/facebookresearch/omnilingual-asr) | All (processor) | Apache-2.0 | Yes |
| Transcription | [Qwen3-ASR](https://huggingface.co/Qwen/Qwen3-ASR-1.7B-hf), [Cohere Transcribe 2](https://huggingface.co/CohereLabs/cohere-transcribe-2.0) (English) | All (GPU) | Apache-2.0 | Yes |
| Transcription | [FireRedASR2](https://huggingface.co/FireRedTeam/FireRedASR2-AED) (Taiwanese) | Fine, Best | Apache-2.0 | Yes |
| Transcription | [Whisper](https://huggingface.co/openai/whisper-large-v3) | Optional | Apache-2.0 | Yes |
| Alignment | [MMS forced aligner](https://huggingface.co/MahmoudAshraf/mms-300m-1130-forced-aligner) | All (GPU) | CC-BY-NC-4.0 | **No** |
| Alignment | [w2v-BERT lyrics](https://huggingface.co/mrfakename/w2v-bert-2.0-music-lyrics-ctc) | All (GPU) | MIT | Yes |
| Alignment | [wav2vec2 Japanese](https://huggingface.co/jonatasgrosman/wav2vec2-large-xlsr-53-japanese), [HuBERT](https://huggingface.co/facebook/hubert-large-ls960-ft) (English) | Faster to Best | Apache-2.0 | Yes |
| Pitch and notes | [SwiftF0](https://github.com/lars76/swift-f0) | Live pitch (built in); imports on the processor | MIT | Yes ³ |
| Pitch, notes, beats | [RMVPE](https://huggingface.co/lj1995/VoiceConversionWebUI), [GAME](https://github.com/openvpi/GAME), [Beat This!](https://github.com/CPJKU/beat_this) | All (GPU) | MIT | Yes |
| Voice activity, language | [FireRedVAD](https://huggingface.co/FireRedTeam/FireRedVAD), [FireRedLID](https://huggingface.co/FireRedTeam/FireRedLID) (Faster to Best, with Cantonese) | All (GPU) | Apache-2.0 | Yes |
| Video titles | [Qwen3.5-2B](https://huggingface.co/unsloth/Qwen3.5-2B-GGUF), run by [llama.cpp](https://github.com/ggml-org/llama.cpp) (MIT) | All (GPU) | Apache-2.0 | Yes |

1. A model without a stated license is not free to use. Ask its author before any commercial use, or choose another separation model.
2. GPL-3.0 allows commercial use. If you pass the model on, for example installed on a machine that you sell, its conditions apply.
3. The author allows commercial use, but notes that some of the training data does not. Whether that affects the model is an open question.

## Where they run

"GPU" stands for an NVIDIA card of the GTX 16 or RTX 20 series or newer, or a Mac with Apple silicon, macOS 14 or later and at least 16 GB of memory. On a Mac the models share the memory of the computer: they get two thirds of it, and the last 5 GB are never used. This has been tested on a virtual Mac, not yet on a real one.

| Mac | Recommended | Also possible |
|---|---|---|
| 8 GB | Faster, on the processor | |
| 16 or 18 GB | Balanced | all |
| 24 GB or more | Best | all |

- To leave the GPU of a Mac to other programs, set `KARAOKE_MPS=0` in the environment of Karaoke Anything. The processor then does all the work.
- Fine and Best use the same models. Best separates in longer pieces, which is slightly cleaner.
- GAME (notes), HT-Demucs, voice activity and video titles run on the processor of a Mac, because their programs have no tested way to use its GPU here.
- If a model fails on the GPU of a Mac, runs out of memory or returns nothing usable, Karaoke Anything does that step once more on the processor. This takes longer and is noted in the log.

## Venues and public services

Avoid the models marked "No" and "Not stated":

- **Processor only:** every model of the default sets allows commercial use. Do not install MMS as well, because Karaoke Anything falls back to other installed models when one fails.
- **GPU:** choose Fastest, because the separation model of Balanced and above has no stated license. Then set the alignment model of every language to w2v-BERT lyrics under Settings > Models > Advanced. Delete MMS if it was downloaded, because alignment uses every installed alignment model.
- **Duets:** do not add the duet models. Duets are then treated like any other song.

You also need the rights to the songs, the lyrics and the public performance.

## Other programs

yt-dlp (GPL-3.0 as an executable), FFmpeg (LGPL on Windows and Linux, GPL on macOS), Deno (MIT), uv (Apache-2.0 or MIT) and cloudflared (Apache-2.0) are separate programs. They are downloaded from their publishers when needed and are not part of the installer. The complete list of third-party packages with their license texts is in [`web/public/licenses.txt`](../web/public/licenses.txt), which a running Karaoke Anything serves at `/licenses.txt`.
