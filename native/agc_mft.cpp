#ifndef NOMINMAX
#define NOMINMAX
#endif
#include <windows.h>
#include <mfapi.h>
#include <mfidl.h>
#include <mftransform.h>
#include <mferror.h>
#include <atomic>
#include <cmath>
#include <cstring>
#include <mutex>
#include <algorithm>

#ifndef MFT_SET_TYPE_FLAGS_TEST_ONLY
#define MFT_SET_TYPE_FLAGS_TEST_ONLY 0x00000001
#endif

// Transparent broadband 0 dBFS Smart AGC + Soft-Knee Compressor + Brickwall Peak Limiter.
// Applies a single identical scalar gain across all channels simultaneously so the
// frequency spectrum (bass/mids/highs) and stereo imaging remain 100% unaltered.
class VeloxAgcMft final : public IMFTransform {
public:
    VeloxAgcMft()
        : ref_count_(1),
          enabled_(true),
          channels_(2),
          sample_rate_(48000),
          bits_per_sample_(32),
          is_float_(true),
          block_align_(8),
          agc_gain_(1.0),
          rms_env_(0.0),
          peak_env_(0.0) {}

    // IUnknown
    HRESULT STDMETHODCALLTYPE QueryInterface(REFIID riid, void** ppv) override {
        if (!ppv) return E_POINTER;
        if (riid == __uuidof(IUnknown) || riid == __uuidof(IMFTransform)) {
            *ppv = static_cast<IMFTransform*>(this);
            AddRef();
            return S_OK;
        }
        *ppv = nullptr;
        return E_NOINTERFACE;
    }

    ULONG STDMETHODCALLTYPE AddRef() override {
        return ref_count_.fetch_add(1, std::memory_order_relaxed) + 1;
    }

    ULONG STDMETHODCALLTYPE Release() override {
        ULONG rc = ref_count_.fetch_sub(1, std::memory_order_acq_rel) - 1;
        if (rc == 0) {
            delete this;
        }
        return rc;
    }

    void SetEnabled(bool enabled) {
        enabled_.store(enabled, std::memory_order_release);
    }

    bool IsEnabled() const {
        return enabled_.load(std::memory_order_acquire);
    }

    void ResetEnvelope() {
        std::lock_guard<std::mutex> lock(lock_);
        agc_gain_ = 1.0;
        rms_env_ = 0.0;
        peak_env_ = 0.0;
    }

    // IMFTransform
    HRESULT STDMETHODCALLTYPE GetStreamLimits(
        DWORD* pdwInputMinimum,
        DWORD* pdwInputMaximum,
        DWORD* pdwOutputMinimum,
        DWORD* pdwOutputMaximum) override {
        if (!pdwInputMinimum || !pdwInputMaximum || !pdwOutputMinimum || !pdwOutputMaximum) {
            return E_POINTER;
        }
        *pdwInputMinimum = 1;
        *pdwInputMaximum = 1;
        *pdwOutputMinimum = 1;
        *pdwOutputMaximum = 1;
        return S_OK;
    }

    HRESULT STDMETHODCALLTYPE GetStreamCount(DWORD* pcInputStreams, DWORD* pcOutputStreams) override {
        if (!pcInputStreams || !pcOutputStreams) return E_POINTER;
        *pcInputStreams = 1;
        *pcOutputStreams = 1;
        return S_OK;
    }

    HRESULT STDMETHODCALLTYPE GetStreamIDs(DWORD, DWORD*, DWORD, DWORD*) override {
        return E_NOTIMPL;
    }

    HRESULT STDMETHODCALLTYPE GetInputStreamInfo(DWORD dwInputStreamID, MFT_INPUT_STREAM_INFO* pStreamInfo) override {
        if (dwInputStreamID != 0) return MF_E_INVALIDSTREAMNUMBER;
        if (!pStreamInfo) return E_POINTER;
        std::lock_guard<std::mutex> lock(lock_);
        pStreamInfo->hnsMaxLatency = 0;
        pStreamInfo->dwFlags = MFT_INPUT_STREAM_WHOLE_SAMPLES |
                               MFT_INPUT_STREAM_FIXED_SAMPLE_SIZE |
                               MFT_INPUT_STREAM_PROCESSES_IN_PLACE;
        pStreamInfo->cbSize = block_align_;
        pStreamInfo->cbMaxLookahead = 0;
        pStreamInfo->cbAlignment = 0;
        return S_OK;
    }

    HRESULT STDMETHODCALLTYPE GetOutputStreamInfo(DWORD dwOutputStreamID, MFT_OUTPUT_STREAM_INFO* pStreamInfo) override {
        if (dwOutputStreamID != 0) return MF_E_INVALIDSTREAMNUMBER;
        if (!pStreamInfo) return E_POINTER;
        std::lock_guard<std::mutex> lock(lock_);
        pStreamInfo->dwFlags = MFT_OUTPUT_STREAM_WHOLE_SAMPLES |
                               MFT_OUTPUT_STREAM_FIXED_SAMPLE_SIZE |
                               MFT_OUTPUT_STREAM_PROVIDES_SAMPLES;
        pStreamInfo->cbSize = block_align_;
        pStreamInfo->cbAlignment = 0;
        return S_OK;
    }

    HRESULT STDMETHODCALLTYPE GetAttributes(IMFAttributes**) override {
        return E_NOTIMPL;
    }

    HRESULT STDMETHODCALLTYPE GetInputStreamAttributes(DWORD, IMFAttributes**) override {
        return E_NOTIMPL;
    }

    HRESULT STDMETHODCALLTYPE GetOutputStreamAttributes(DWORD, IMFAttributes**) override {
        return E_NOTIMPL;
    }

    HRESULT STDMETHODCALLTYPE DeleteInputStream(DWORD) override {
        return E_NOTIMPL;
    }

    HRESULT STDMETHODCALLTYPE AddInputStreams(DWORD, DWORD*) override {
        return E_NOTIMPL;
    }

    HRESULT STDMETHODCALLTYPE GetInputAvailableType(DWORD dwInputStreamID, DWORD dwTypeIndex, IMFMediaType** ppType) override {
        if (dwInputStreamID != 0) return MF_E_INVALIDSTREAMNUMBER;
        if (!ppType) return E_POINTER;
        if (dwTypeIndex > 1) return MF_E_NO_MORE_TYPES;
        std::lock_guard<std::mutex> lock(lock_);
        if (input_type_) {
            if (dwTypeIndex > 0) return MF_E_NO_MORE_TYPES;
            *ppType = input_type_;
            (*ppType)->AddRef();
            return S_OK;
        }
        return CreateCandidateType(dwTypeIndex == 0, ppType);
    }

    HRESULT STDMETHODCALLTYPE GetOutputAvailableType(DWORD dwOutputStreamID, DWORD dwTypeIndex, IMFMediaType** ppType) override {
        if (dwOutputStreamID != 0) return MF_E_INVALIDSTREAMNUMBER;
        if (!ppType) return E_POINTER;
        std::lock_guard<std::mutex> lock(lock_);
        if (!input_type_) return MF_E_TRANSFORM_TYPE_NOT_SET;
        if (dwTypeIndex > 0) return MF_E_NO_MORE_TYPES;
        *ppType = input_type_;
        (*ppType)->AddRef();
        return S_OK;
    }

    HRESULT STDMETHODCALLTYPE SetInputType(DWORD dwInputStreamID, IMFMediaType* pType, DWORD dwFlags) override {
        if (dwInputStreamID != 0) return MF_E_INVALIDSTREAMNUMBER;
        std::lock_guard<std::mutex> lock(lock_);
        if (!pType) {
            if (dwFlags & MFT_SET_TYPE_FLAGS_TEST_ONLY) return S_OK;
            ReleaseTypesLocked();
            return S_OK;
        }
        UINT32 ch = 0, sr = 0, bps = 0, align = 0;
        bool is_flt = false;
        if (!ValidateAudioType(pType, ch, sr, bps, align, is_flt)) {
            return MF_E_INVALIDMEDIATYPE;
        }
        if (dwFlags & MFT_SET_TYPE_FLAGS_TEST_ONLY) {
            return S_OK;
        }
        ReleaseTypesLocked();
        input_type_ = pType;
        input_type_->AddRef();
        output_type_ = pType;
        output_type_->AddRef();
        channels_ = ch;
        sample_rate_ = sr;
        bits_per_sample_ = bps;
        block_align_ = align;
        is_float_ = is_flt;
        agc_gain_ = 1.0;
        rms_env_ = 0.0;
        peak_env_ = 0.0;
        return S_OK;
    }

    HRESULT STDMETHODCALLTYPE SetOutputType(DWORD dwOutputStreamID, IMFMediaType* pType, DWORD dwFlags) override {
        if (dwOutputStreamID != 0) return MF_E_INVALIDSTREAMNUMBER;
        std::lock_guard<std::mutex> lock(lock_);
        if (!pType) {
            if (dwFlags & MFT_SET_TYPE_FLAGS_TEST_ONLY) return S_OK;
            if (output_type_) {
                output_type_->Release();
                output_type_ = nullptr;
            }
            return S_OK;
        }
        if (!input_type_) return MF_E_TRANSFORM_TYPE_NOT_SET;
        UINT32 ch = 0, sr = 0, bps = 0, align = 0;
        bool is_flt = false;
        if (!ValidateAudioType(pType, ch, sr, bps, align, is_flt)) {
            return MF_E_INVALIDMEDIATYPE;
        }
        if (ch != channels_ || sr != sample_rate_ || bps != bits_per_sample_ || is_flt != is_float_) {
            return MF_E_INVALIDMEDIATYPE;
        }
        if (dwFlags & MFT_SET_TYPE_FLAGS_TEST_ONLY) return S_OK;
        if (output_type_) output_type_->Release();
        output_type_ = pType;
        output_type_->AddRef();
        return S_OK;
    }

    HRESULT STDMETHODCALLTYPE GetInputCurrentType(DWORD dwInputStreamID, IMFMediaType** ppType) override {
        if (dwInputStreamID != 0) return MF_E_INVALIDSTREAMNUMBER;
        if (!ppType) return E_POINTER;
        std::lock_guard<std::mutex> lock(lock_);
        if (!input_type_) return MF_E_TRANSFORM_TYPE_NOT_SET;
        *ppType = input_type_;
        (*ppType)->AddRef();
        return S_OK;
    }

    HRESULT STDMETHODCALLTYPE GetOutputCurrentType(DWORD dwOutputStreamID, IMFMediaType** ppType) override {
        if (dwOutputStreamID != 0) return MF_E_INVALIDSTREAMNUMBER;
        if (!ppType) return E_POINTER;
        std::lock_guard<std::mutex> lock(lock_);
        if (!output_type_) return MF_E_TRANSFORM_TYPE_NOT_SET;
        *ppType = output_type_;
        (*ppType)->AddRef();
        return S_OK;
    }

    HRESULT STDMETHODCALLTYPE GetInputStatus(DWORD dwInputStreamID, DWORD* pdwFlags) override {
        if (dwInputStreamID != 0) return MF_E_INVALIDSTREAMNUMBER;
        if (!pdwFlags) return E_POINTER;
        std::lock_guard<std::mutex> lock(lock_);
        *pdwFlags = pending_sample_ ? 0 : MFT_INPUT_STATUS_ACCEPT_DATA;
        return S_OK;
    }

    HRESULT STDMETHODCALLTYPE GetOutputStatus(DWORD* pdwFlags) override {
        if (!pdwFlags) return E_POINTER;
        std::lock_guard<std::mutex> lock(lock_);
        *pdwFlags = pending_sample_ ? MFT_OUTPUT_STATUS_SAMPLE_READY : 0;
        return S_OK;
    }

    HRESULT STDMETHODCALLTYPE SetOutputBounds(LONGLONG, LONGLONG) override {
        return E_NOTIMPL;
    }

    HRESULT STDMETHODCALLTYPE ProcessEvent(DWORD, IMFMediaEvent*) override {
        return S_OK;
    }

    HRESULT STDMETHODCALLTYPE ProcessMessage(MFT_MESSAGE_TYPE eMessage, ULONG_PTR) override {
        std::lock_guard<std::mutex> lock(lock_);
        switch (eMessage) {
            case MFT_MESSAGE_COMMAND_FLUSH:
                if (pending_sample_) {
                    pending_sample_->Release();
                    pending_sample_ = nullptr;
                }
                agc_gain_ = 1.0;
                rms_env_ = 0.0;
                peak_env_ = 0.0;
                break;
            case MFT_MESSAGE_NOTIFY_BEGIN_STREAMING:
            case MFT_MESSAGE_NOTIFY_START_OF_STREAM:
            case MFT_MESSAGE_NOTIFY_END_OF_STREAM:
            case MFT_MESSAGE_NOTIFY_END_STREAMING:
            case MFT_MESSAGE_COMMAND_DRAIN:
                break;
            default:
                break;
        }
        return S_OK;
    }

    HRESULT STDMETHODCALLTYPE ProcessInput(DWORD dwInputStreamID, IMFSample* pSample, DWORD) override {
        if (dwInputStreamID != 0) return MF_E_INVALIDSTREAMNUMBER;
        if (!pSample) return E_POINTER;
        std::lock_guard<std::mutex> lock(lock_);
        if (!input_type_ || !output_type_) return MF_E_TRANSFORM_TYPE_NOT_SET;
        if (pending_sample_) return MF_E_NOTACCEPTING;
        pending_sample_ = pSample;
        pending_sample_->AddRef();
        return S_OK;
    }

    HRESULT STDMETHODCALLTYPE ProcessOutput(
        DWORD,
        DWORD cOutputBufferCount,
        MFT_OUTPUT_DATA_BUFFER* pOutputSamples,
        DWORD* pdwStatus) override {
        if (pdwStatus) *pdwStatus = 0;
        if (cOutputBufferCount < 1 || !pOutputSamples) return E_INVALIDARG;

        std::lock_guard<std::mutex> lock(lock_);
        if (!pending_sample_) return MF_E_TRANSFORM_NEED_MORE_INPUT;

        IMFSample* sample = pending_sample_;
        pending_sample_ = nullptr;

        if (enabled_.load(std::memory_order_acquire)) {
            ProcessSampleInPlaceLocked(sample);
        }

        pOutputSamples[0].dwStreamID = 0;
        pOutputSamples[0].pSample = sample;
        pOutputSamples[0].dwStatus = 0;
        pOutputSamples[0].pEvents = nullptr;
        return S_OK;
    }

private:
    ~VeloxAgcMft() {
        ReleaseTypesLocked();
        if (pending_sample_) {
            pending_sample_->Release();
            pending_sample_ = nullptr;
        }
    }

    void ReleaseTypesLocked() {
        if (input_type_) {
            input_type_->Release();
            input_type_ = nullptr;
        }
        if (output_type_) {
            output_type_->Release();
            output_type_ = nullptr;
        }
    }

    static HRESULT CreateCandidateType(bool as_float, IMFMediaType** ppType) {
        IMFMediaType* mt = nullptr;
        HRESULT hr = MFCreateMediaType(&mt);
        if (FAILED(hr)) return hr;
        mt->SetGUID(MF_MT_MAJOR_TYPE, MFMediaType_Audio);
        mt->SetGUID(MF_MT_SUBTYPE, as_float ? MFAudioFormat_Float : MFAudioFormat_PCM);
        mt->SetUINT32(MF_MT_AUDIO_NUM_CHANNELS, 2);
        mt->SetUINT32(MF_MT_AUDIO_SAMPLES_PER_SECOND, 48000);
        UINT32 bps = as_float ? 32 : 16;
        UINT32 align = 2 * (bps / 8);
        mt->SetUINT32(MF_MT_AUDIO_BITS_PER_SAMPLE, bps);
        mt->SetUINT32(MF_MT_AUDIO_BLOCK_ALIGNMENT, align);
        mt->SetUINT32(MF_MT_AUDIO_AVG_BYTES_PER_SECOND, 48000 * align);
        mt->SetUINT32(MF_MT_ALL_SAMPLES_INDEPENDENT, TRUE);
        *ppType = mt;
        return S_OK;
    }

    static bool ValidateAudioType(
        IMFMediaType* pType,
        UINT32& ch,
        UINT32& sr,
        UINT32& bps,
        UINT32& align,
        bool& is_flt) {
        GUID major = GUID_NULL, sub = GUID_NULL;
        if (FAILED(pType->GetGUID(MF_MT_MAJOR_TYPE, &major)) || major != MFMediaType_Audio) {
            return false;
        }
        if (FAILED(pType->GetGUID(MF_MT_SUBTYPE, &sub))) {
            return false;
        }
        if (sub == MFAudioFormat_Float) {
            is_flt = true;
        } else if (sub == MFAudioFormat_PCM) {
            is_flt = false;
        } else {
            return false;
        }

        if (FAILED(pType->GetUINT32(MF_MT_AUDIO_NUM_CHANNELS, &ch)) || ch == 0 || ch > 16) {
            return false;
        }
        if (FAILED(pType->GetUINT32(MF_MT_AUDIO_SAMPLES_PER_SECOND, &sr)) || sr == 0) {
            return false;
        }
        if (FAILED(pType->GetUINT32(MF_MT_AUDIO_BITS_PER_SAMPLE, &bps))) {
            bps = is_flt ? 32 : 16;
        }
        if (is_flt && bps != 32) return false;
        if (!is_flt && bps != 16) return false;
        if (FAILED(pType->GetUINT32(MF_MT_AUDIO_BLOCK_ALIGNMENT, &align)) || align == 0) {
            align = ch * (bps / 8);
        }
        return true;
    }

    void ProcessSampleInPlaceLocked(IMFSample* sample) {
        IMFMediaBuffer* buffer = nullptr;
        if (FAILED(sample->ConvertToContiguousBuffer(&buffer)) || !buffer) {
            return;
        }

        BYTE* data = nullptr;
        DWORD max_len = 0, cur_len = 0;
        if (SUCCEEDED(buffer->Lock(&data, &max_len, &cur_len)) && data && cur_len >= block_align_) {
            const UINT32 frames = cur_len / block_align_;
            const double sr = static_cast<double>(sample_rate_ > 0 ? sample_rate_ : 48000);

            // Envelope constants:
            // - Fast RMS detector (~20 ms) + instantaneous peak follower (~0.5 ms attack, ~80 ms release)
            // - Slow transparent AGC makeup (~180 ms rise, ~40 ms pull-down) targeting -10 dBFS RMS
            //   and hard ceiling at -0.1 dBFS (0.9885 linear) -> full 0 dBFS dynamic loudness without clipping!
            const double rms_alpha = 1.0 - std::exp(-1.0 / (0.020 * sr));
            const double peak_release = std::exp(-1.0 / (0.080 * sr));
            const double agc_up = 1.0 - std::exp(-1.0 / (0.220 * sr));
            const double agc_down = 1.0 - std::exp(-1.0 / (0.015 * sr));

            const double target_rms = 0.2818;   // -11 dBFS RMS target -> peaks naturally sit at ~0 dBFS
            const double noise_gate = 0.00056;  // -65 dBFS gate so silence/noise floor is not boosted
            const double max_gain = 15.8489;    // +24 dB max automatic gain
            const double ceiling = 0.9885;      // -0.1 dBFS brickwall peak ceiling

            if (is_float_) {
                float* pcm = reinterpret_cast<float*>(data);
                for (UINT32 f = 0; f < frames; ++f) {
                    double frame_sq = 0.0;
                    double frame_peak = 0.0;
                    const UINT32 base = f * channels_;
                    for (UINT32 c = 0; c < channels_; ++c) {
                        const double s = static_cast<double>(pcm[base + c]);
                        frame_sq += s * s;
                        const double a = std::fabs(s);
                        if (a > frame_peak) frame_peak = a;
                    }
                    const double mean_sq = frame_sq / static_cast<double>(channels_);
                    rms_env_ += rms_alpha * (mean_sq - rms_env_);
                    const double rms = std::sqrt(rms_env_ > 0.0 ? rms_env_ : 0.0);

                    if (frame_peak > peak_env_) {
                        peak_env_ = frame_peak;
                    } else {
                        peak_env_ *= peak_release;
                    }

                    double desired_gain = agc_gain_;
                    if (rms > noise_gate) {
                        desired_gain = std::min(max_gain, target_rms / rms);
                    }
                    // Soft-knee limiting against peak ceiling before applying gain
                    if (peak_env_ > 1e-6) {
                        const double max_safe_gain = ceiling / peak_env_;
                        if (desired_gain > max_safe_gain) {
                            desired_gain = max_safe_gain;
                        }
                    }
                    desired_gain = std::clamp(desired_gain, 0.1, max_gain);

                    const double rate = (desired_gain < agc_gain_) ? agc_down : agc_up;
                    agc_gain_ += rate * (desired_gain - agc_gain_);

                    // Instant safety limiter for single-frame transients
                    double final_gain = agc_gain_;
                    if (frame_peak * final_gain > ceiling && frame_peak > 1e-7) {
                        final_gain = ceiling / frame_peak;
                    }

                    const float g = static_cast<float>(final_gain);
                    for (UINT32 c = 0; c < channels_; ++c) {
                        pcm[base + c] = std::clamp(pcm[base + c] * g, -0.999f, 0.999f);
                    }
                }
            } else {
                int16_t* pcm = reinterpret_cast<int16_t*>(data);
                constexpr double inv32768 = 1.0 / 32768.0;
                for (UINT32 f = 0; f < frames; ++f) {
                    double frame_sq = 0.0;
                    double frame_peak = 0.0;
                    const UINT32 base = f * channels_;
                    for (UINT32 c = 0; c < channels_; ++c) {
                        const double s = static_cast<double>(pcm[base + c]) * inv32768;
                        frame_sq += s * s;
                        const double a = std::fabs(s);
                        if (a > frame_peak) frame_peak = a;
                    }
                    const double mean_sq = frame_sq / static_cast<double>(channels_);
                    rms_env_ += rms_alpha * (mean_sq - rms_env_);
                    const double rms = std::sqrt(rms_env_ > 0.0 ? rms_env_ : 0.0);

                    if (frame_peak > peak_env_) {
                        peak_env_ = frame_peak;
                    } else {
                        peak_env_ *= peak_release;
                    }

                    double desired_gain = agc_gain_;
                    if (rms > noise_gate) {
                        desired_gain = std::min(max_gain, target_rms / rms);
                    }
                    if (peak_env_ > 1e-6) {
                        const double max_safe_gain = ceiling / peak_env_;
                        if (desired_gain > max_safe_gain) {
                            desired_gain = max_safe_gain;
                        }
                    }
                    desired_gain = std::clamp(desired_gain, 0.1, max_gain);

                    const double rate = (desired_gain < agc_gain_) ? agc_down : agc_up;
                    agc_gain_ += rate * (desired_gain - agc_gain_);

                    double final_gain = agc_gain_;
                    if (frame_peak * final_gain > ceiling && frame_peak > 1e-7) {
                        final_gain = ceiling / frame_peak;
                    }

                    for (UINT32 c = 0; c < channels_; ++c) {
                        const double scaled = static_cast<double>(pcm[base + c]) * final_gain;
                        const long rounded = std::lround(std::clamp(scaled, -32767.0, 32767.0));
                        pcm[base + c] = static_cast<int16_t>(rounded);
                    }
                }
            }

            buffer->Unlock();
        }
        buffer->Release();
    }

    std::atomic<ULONG> ref_count_;
    std::atomic<bool> enabled_;
    std::mutex lock_;
    IMFMediaType* input_type_ = nullptr;
    IMFMediaType* output_type_ = nullptr;
    IMFSample* pending_sample_ = nullptr;
    UINT32 channels_;
    UINT32 sample_rate_;
    UINT32 bits_per_sample_;
    bool is_float_;
    UINT32 block_align_;
    double agc_gain_;
    double rms_env_;
    double peak_env_;
};

extern "C" {
HRESULT VeloxCreateAgcMft(void** ppOut) {
    if (!ppOut) return E_POINTER;
    auto* mft = new (std::nothrow) VeloxAgcMft();
    if (!mft) return E_OUTOFMEMORY;
    *ppOut = static_cast<void*>(static_cast<IMFTransform*>(mft));
    return S_OK;
}

void VeloxAgcSetEnabled(void* ptr, bool enabled) {
    if (!ptr) return;
    static_cast<VeloxAgcMft*>(static_cast<IMFTransform*>(ptr))->SetEnabled(enabled);
}

void VeloxAgcReset(void* ptr) {
    if (!ptr) return;
    static_cast<VeloxAgcMft*>(static_cast<IMFTransform*>(ptr))->ResetEnvelope();
}
}
