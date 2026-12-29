#include "AAX.h"
#include "AAX_CEffectGUI.h"
#include "AAX_CEffectParameters.h"
#include "AAX_CHostProcessor.h"
#include "AAX_CParameter.h"
#include "AAX_CString.h"
#include "AAX_Errors.h"
#include "AAX_ICollection.h"
#include "AAX_IComponentDescriptor.h"
#include "AAX_IController.h"
#include "AAX_IDisplayDelegate.h"
#include "AAX_IEffectDescriptor.h"
#include "AAX_IHostProcessorDelegate.h"
#include "AAX_IMIDINode.h"
#include "AAX_IPropertyMap.h"
#include "AAX_ITaperDelegate.h"
#include "AAX_ITransport.h"
#include "AAX_IViewContainer.h"
#include "AAX_Init.h"
#include "AAX_Version.h"
#include "acfresult.h"
#include "acfunknown.h"

#if __has_include("AAX_TransportTypes.h")
#include "AAX_TransportTypes.h"
#define SYRUP_HAS_TRANSPORT_STATE 1
#else
#define SYRUP_HAS_TRANSPORT_STATE 0
#endif

#include <algorithm>
#include <atomic>
#include <cmath>
#include <cstddef>
#include <cstdint>
#include <cstring>
#include <limits>
#include <string>
#include <utility>
#include <vector>

#if AAX_SDK_VERSION < 0x0203
#error "SYRUP needs AAX SDK 2.3.2 or newer"
#endif

extern "C" {

typedef void (*SyrupWrite)(void* target, const char* text, size_t length);
typedef bool (*SyrupSendMidi)(void* node, uint32_t frame, const uint8_t* bytes, uint32_t length);

struct SyrupInfo {
    uint32_t manufacturer;
    uint32_t product;
    uint32_t native;
    uint32_t audiosuite;
    uint32_t category;
    uint32_t version;
    uint32_t inputs;
    uint32_t outputs;
    uint32_t input_format;
    uint32_t output_format;
    uint32_t offline;
    bool has_sidechain;
    bool has_midi_input;
    bool has_midi_output;
    bool has_bypass;
    bool has_gain_reduction;
};

struct SyrupParam {
    double minimum;
    double maximum;
    double initial;
    uint32_t steps;
    bool is_automatable;
    bool is_bypass;
};

struct SyrupTransport {
    double tempo;
    double beats;
    double bar_start;
    double loop_start;
    double loop_end;
    int64_t samples;
    int32_t meter_top;
    int32_t meter_bottom;
    bool has_samples;
    int8_t is_playing;
    int8_t is_recording;
};

struct SyrupMidi {
    uint32_t frame;
    uint32_t length;
    uint8_t bytes[4];
    uint8_t is_immediate;
};

struct SyrupBlock {
    float* const* inputs;
    float* const* outputs;
    float* sidechain;
    const SyrupMidi* midi;
    void* midi_output;
    SyrupSendMidi send_midi;
    int64_t state;
    uint32_t midi_count;
    uint32_t frames;
    SyrupTransport transport;
};

struct SyrupEditorHost {
    void* params;
    void* window;
    void (*edit)(void* params, uint32_t index, uint32_t kind, double normalized);
    bool (*resize)(void* window, uint32_t width, uint32_t height);
};

struct SyrupClipSetup {
    double sample_rate;
    uint64_t frames;
    uint32_t channels;
    uint32_t max_frames;
};

struct SyrupClip {
    const float* const* inputs;
    float* const* outputs;
    void* host;
    uint32_t (*read)(const SyrupClip* clip, uint64_t position, uint32_t frames);
    uint32_t input_count;
    uint32_t output_count;
    uint32_t frames;
};

struct SyrupEffect {
    uint32_t (*layout_count)();
    bool (*info)(uint32_t layout, SyrupInfo* info);
    void (*text)(uint32_t which, uint32_t limit, void* target, SyrupWrite write);
    void* (*create)(uint32_t layout);
    void (*destroy)(void* plugin);
    bool (*prepare)(void* plugin, double sample_rate, uint32_t* latency);
    bool (*needs_restart)(void* plugin);
    void (*reset)(void* plugin);
    float (*render)(void* plugin, const SyrupBlock* block);
    uint32_t (*param_count)(void* plugin);
    void (*param)(void* plugin, uint32_t index, SyrupParam* param);
    void (*param_id)(void* plugin, uint32_t index, void* target, SyrupWrite write);
    void (*param_name)(void* plugin, uint32_t index, uint32_t limit, void* target, SyrupWrite write);
    double (*to_normalized)(void* plugin, uint32_t index, double value);
    double (*from_normalized)(void* plugin, uint32_t index, double normalized);
    void (*to_text)(void* plugin, uint32_t index, double value, uint32_t limit, void* target, SyrupWrite write);
    bool (*from_text)(void* plugin, uint32_t index, const char* text, size_t length, double* value);
    void (*stage)(void* plugin, uint32_t index, double normalized);
    void (*commit)(void* plugin, int64_t state);
    double (*current)(void* plugin, uint32_t index);
    bool (*next_edit)(void* plugin, uint32_t* index, uint32_t* kind, double* normalized);
    size_t (*save)(void* plugin);
    bool (*saved)(void* plugin, void* target, size_t length);
    bool (*load)(void* plugin, const void* data, size_t length);
    bool (*matches)(void* plugin, const void* data, size_t length);
    bool (*editor_create)(void* plugin);
    bool (*editor_open)(void* plugin, void* parent, const SyrupEditorHost* host);
    void (*editor_close)(void* plugin);
    void (*editor_size)(void* plugin, uint32_t* width, uint32_t* height);
    bool (*editor_scale)(void* plugin, double scale);
    bool (*offline_open)(void* plugin);
    void (*offline_close)(void* plugin);
    uint64_t (*offline_frames)(void* plugin, uint64_t frames, double sample_rate);
    bool (*offline_prepare)(void* plugin, const SyrupClipSetup* setup, bool is_analysis);
    bool (*offline_analyze)(void* plugin, uint64_t position, const SyrupClip* clip);
    bool (*offline_analyzed)(void* plugin);
    bool (*offline_render)(void* plugin, uint64_t position, const SyrupClip* clip);
    void (*ids)();
    void (*pages)();
};

}

namespace {

static_assert(sizeof(SyrupMidi) == sizeof(AAX_CMidiPacket), "MIDI packets changed");
static_assert(offsetof(SyrupMidi, frame) == offsetof(AAX_CMidiPacket, mTimestamp), "MIDI packets changed");
static_assert(offsetof(SyrupMidi, length) == offsetof(AAX_CMidiPacket, mLength), "MIDI packets changed");
static_assert(offsetof(SyrupMidi, bytes) == offsetof(AAX_CMidiPacket, mData), "MIDI packets changed");
static_assert(offsetof(SyrupMidi, is_immediate) == offsetof(AAX_CMidiPacket, mIsImmediate), "MIDI packets changed");

enum Text : uint32_t { kId, kName, kVendor };
enum Edit : uint32_t { kBegin, kChange, kEnd, kState };
enum Offline : uint32_t { kLiveOnly, kNoAnalysis, kOptionalAnalysis, kRequiredAnalysis };

constexpr AAX_CTypeID kStateChunk = 'SYRP';
constexpr AAX_CTypeID kGainReduction = 'SyGR';
constexpr const char* kOfflineSuffix = ".offline";
constexpr const char* kPageTables = "PageTables.xml";
constexpr AAX_CTypeID kParamsPointer = 'SyPt';
constexpr double kTicksPerBeat = 960000.0;
constexpr double kDisplayTicksPerBeat = 960.0;
constexpr double kUnknown = std::numeric_limits<double>::quiet_NaN();

const SyrupEffect* g_effects = nullptr;
size_t g_effect_count = 0;

void write_string(void* target, const char* text, size_t length)
{
    static_cast<std::string*>(target)->assign(text, length);
}

std::string effect_text(const SyrupEffect& effect, Text which, uint32_t limit)
{
    std::string text;
    effect.text(which, limit, &text, write_string);
    return text;
}

struct Context {
    float** inputs;
    float** outputs;
    int32_t* frames;
    int32_t* sidechain;
    int64_t* state;
    void** params;
    AAX_IMIDINode* midi_input;
    AAX_IMIDINode* midi_output;
    AAX_IMIDINode* transport;
    float** meters;
};

class Taper : public AAX_ITaperDelegate<double> {
public:
    Taper(const SyrupEffect* effect, void* plugin, uint32_t index, const SyrupParam& param)
        : effect_(effect), plugin_(plugin), index_(index), param_(param) {}
    Taper* Clone() const override { return new Taper(*this); }
    double GetMaximumValue() const override { return param_.maximum; }
    double GetMinimumValue() const override { return param_.minimum; }
    double ConstrainRealValue(double value) const override
    {
        return NormalizedToReal(RealToNormalized(value));
    }
    double NormalizedToReal(double normalized) const override
    {
        return effect_->from_normalized(plugin_, index_, normalized);
    }
    double RealToNormalized(double value) const override
    {
        return effect_->to_normalized(plugin_, index_, value);
    }

private:
    const SyrupEffect* effect_;
    void* plugin_;
    uint32_t index_;
    SyrupParam param_;
};

class Display : public AAX_IDisplayDelegate<double> {
public:
    Display(const SyrupEffect* effect, void* plugin, uint32_t index)
        : effect_(effect), plugin_(plugin), index_(index) {}
    Display* Clone() const override { return new Display(*this); }
    bool ValueToString(double value, AAX_CString* text) const override
    {
        return ValueToString(value, 255, text);
    }
    bool ValueToString(double value, int32_t limit, AAX_CString* text) const override
    {
        std::string result;
        effect_->to_text(plugin_, index_, value, limit > 0 ? limit : 0, &result, write_string);
        *text = AAX_CString(result.c_str());
        return true;
    }
    bool StringToValue(const AAX_CString& text, double* value) const override
    {
        return effect_->from_text(plugin_, index_, text.CString(), text.Length(), value);
    }

private:
    const SyrupEffect* effect_;
    void* plugin_;
    uint32_t index_;
};

uint32_t input_stem(const SyrupInfo& info)
{
    const uint32_t format = info.input_format != 0 ? info.input_format : info.output_format;
    return format != 0 ? format : static_cast<uint32_t>(AAX_eStemFormat_Stereo);
}

uint32_t output_stem(const SyrupInfo& info)
{
    const uint32_t format = info.output_format != 0 ? info.output_format : info.input_format;
    return format != 0 ? format : static_cast<uint32_t>(AAX_eStemFormat_Stereo);
}

class Params : public AAX_CEffectParameters {
public:
    static AAX_CEffectParameters* AAX_CALLBACK create() { return new Params; }

    ~Params() override
    {
        if (plugin_) {
            effect_->destroy(plugin_);
        }
    }

    AAX_Result EffectInit() override
    {
        AAX_CString id;
        AAX_Result result = Controller()->GetEffectID(&id);
        if (result != AAX_SUCCESS) {
            return result;
        }
        for (size_t index = 0; index < g_effect_count; ++index) {
            const std::string live = effect_text(g_effects[index], kId, 255);
            if (live == id.CString() || live + kOfflineSuffix == id.CString()) {
                effect_ = &g_effects[index];
                is_offline_ = live != id.CString();
            }
        }
        uint32_t layout = 0;
        if (!effect_ || !find_layout(&layout) || !effect_->info(layout, &info_)) {
            return AAX_ERROR_NULL_OBJECT;
        }
        plugin_ = effect_->create(layout);
        if (!plugin_) {
            return AAX_ERROR_NULL_OBJECT;
        }
        const uint32_t count = effect_->param_count(plugin_);
        for (uint32_t index = 0; index < count; ++index) {
            add_param(index);
        }
        if (is_offline_) {
            return AAX_SUCCESS;
        }
        return prepare();
    }

    AAX_Result UpdateParameterNormalizedValue(AAX_CParamID id, double value, AAX_EUpdateSource source) override
    {
        const AAX_Result result = AAX_CEffectParameters::UpdateParameterNormalizedValue(id, value, source);
        int32_t index = 0;
        if (result == AAX_SUCCESS && GetParameterIndex(id, &index) == AAX_SUCCESS) {
            effect_->stage(plugin_, static_cast<uint32_t>(index), value);
        }
        return result;
    }

    AAX_Result GenerateCoefficients() override
    {
        const AAX_Result result = AAX_CEffectParameters::GenerateCoefficients();
        if (result != AAX_SUCCESS) {
            return result;
        }
        const int64_t state = ++state_;
        effect_->commit(plugin_, state);
        if (is_offline_) {
            return AAX_SUCCESS;
        }
        return Controller()->PostPacket(AAX_FIELD_INDEX(Context, state), &state, sizeof(state));
    }

    AAX_Result ResetFieldData(AAX_CFieldIndex field, void* data, uint32_t size) const override
    {
        if (field == AAX_FIELD_INDEX(Context, params) && size == sizeof(void*)) {
            const void* self = this;
            std::memcpy(data, &self, sizeof(self));
            return AAX_SUCCESS;
        }
        return AAX_CEffectParameters::ResetFieldData(field, data, size);
    }

    AAX_Result TimerWakeup() override
    {
        uint32_t index = 0;
        uint32_t kind = 0;
        double value = 0.0;
        while (effect_->next_edit(plugin_, &index, &kind, &value)) {
            edit(index, kind, value);
        }
        if (!is_offline_ && effect_->needs_restart(plugin_)) {
            const AAX_Result result = prepare();
            if (result != AAX_SUCCESS) {
                return result;
            }
        }
        return AAX_CEffectParameters::TimerWakeup();
    }

    AAX_Result GetNumberOfChunks(int32_t* count) const override
    {
        if (!count) {
            return AAX_ERROR_NULL_ARGUMENT;
        }
        *count = 1;
        return AAX_SUCCESS;
    }

    AAX_Result GetChunkIDFromIndex(int32_t index, AAX_CTypeID* id) const override
    {
        if (!id) {
            return AAX_ERROR_NULL_ARGUMENT;
        }
        *id = index == 0 ? kStateChunk : 0;
        return index == 0 ? AAX_SUCCESS : AAX_ERROR_INVALID_CHUNK_INDEX;
    }

    AAX_Result GetChunkSize(AAX_CTypeID id, uint32_t* size) const override
    {
        if (!size) {
            return AAX_ERROR_NULL_ARGUMENT;
        }
        *size = 0;
        if (id != kStateChunk) {
            return AAX_ERROR_INVALID_CHUNK_ID;
        }
        const size_t length = effect_->save(plugin_);
        if (length == 0 || length > static_cast<size_t>(std::numeric_limits<int32_t>::max())) {
            return AAX_ERROR_INCORRECT_CHUNK_SIZE;
        }
        saved_length_ = static_cast<int32_t>(length);
        *size = static_cast<uint32_t>(length);
        return AAX_SUCCESS;
    }

    AAX_Result GetChunk(AAX_CTypeID id, AAX_SPlugInChunk* chunk) const override
    {
        if (!chunk) {
            return AAX_ERROR_NULL_ARGUMENT;
        }
        if (id != kStateChunk) {
            return AAX_ERROR_INVALID_CHUNK_ID;
        }
        chunk->fVersion = 1;
        std::memset(chunk->fName, 0, sizeof(chunk->fName));
        std::memcpy(chunk->fName, "SYRUP State", 11);
        const int32_t length = std::exchange(saved_length_, 0);
        const bool fits = length > 0 && (chunk->fSize <= 0 || chunk->fSize == length);
        if (!fits || !effect_->saved(plugin_, chunk->fData, static_cast<size_t>(length))) {
            return AAX_ERROR_INCORRECT_CHUNK_SIZE;
        }
        chunk->fSize = length;
        return AAX_SUCCESS;
    }

    AAX_Result SetChunk(AAX_CTypeID id, const AAX_SPlugInChunk* chunk) override
    {
        if (!chunk) {
            return AAX_ERROR_NULL_ARGUMENT;
        }
        if (id != kStateChunk) {
            return AAX_ERROR_INVALID_CHUNK_ID;
        }
        if (chunk->fSize <= 0 || !effect_->load(plugin_, chunk->fData, chunk->fSize)) {
            return AAX_ERROR_MALFORMED_CHUNK;
        }
        for (int32_t index = 0; index < mParameterManager.NumParameters(); ++index) {
            AAX_IParameter* param = mParameterManager.GetParameter(index);
            if (param && std::strcmp(param->Identifier(), cDefaultMasterBypassID) != 0) {
                param->SetNormalizedValue(effect_->current(plugin_, static_cast<uint32_t>(index)));
            }
        }
        ++mNumPlugInChanges;
        return AAX_SUCCESS;
    }

    AAX_Result CompareActiveChunk(const AAX_SPlugInChunk* chunk, AAX_CBoolean* is_equal) const override
    {
        if (!chunk || !is_equal) {
            return AAX_ERROR_NULL_ARGUMENT;
        }
        *is_equal = chunk->fChunkID != kStateChunk
            || (chunk->fSize > 0 && effect_->matches(plugin_, chunk->fData, chunk->fSize));
        return AAX_SUCCESS;
    }

    AAX_Result GetCustomData(AAX_CTypeID id, uint32_t size, void* data, uint32_t* written) const override
    {
        if (id != kParamsPointer) {
            return AAX_CEffectParameters::GetCustomData(id, size, data, written);
        }
        if (!data || !written || size < sizeof(void*)) {
            return AAX_ERROR_NULL_ARGUMENT;
        }
        const void* self = this;
        std::memcpy(data, &self, sizeof(self));
        *written = sizeof(self);
        return AAX_SUCCESS;
    }

    AAX_Result NotificationReceived(AAX_CTypeID type, const void* data, uint32_t size) override
    {
#if SYRUP_HAS_TRANSPORT_STATE
        if (type == AAX_eNotificationEvent_TransportStateChanged && data
            && size >= sizeof(AAX_TransportStateInfo_V1)) {
            const auto* info = static_cast<const AAX_TransportStateInfo_V1*>(data);
            is_recording_.store(info->mIsRecording ? 1 : 0, std::memory_order_relaxed);
        }
#endif
        return AAX_CEffectParameters::NotificationReceived(type, data, size);
    }

    void edit(uint32_t index, uint32_t kind, double normalized)
    {
        if (kind == kState) {
            ++mNumPlugInChanges;
            return;
        }
        AAX_IParameter* param = mParameterManager.GetParameter(static_cast<int32_t>(index));
        if (!param) {
            return;
        }
        if (kind == kBegin) {
            param->Touch();
        } else if (kind == kChange) {
            param->SetNormalizedValue(normalized);
        } else {
            param->Release();
        }
    }

    const SyrupEffect* effect() const { return effect_; }
    void* plugin() const { return plugin_; }

    static void AAX_CALLBACK process(Context* const begin[], const void* end)
    {
        for (Context* const* each = begin; each != end; ++each) {
            const Context& context = **each;
            Params* params = context.params ? static_cast<Params*>(*context.params) : nullptr;
            if (params) {
                params->render(context);
            }
        }
    }

    static int32_t AAX_CALLBACK initialize(const Context* context, AAX_EComponentInstanceInitAction action)
    {
        if (action == AAX_eComponentInstanceInitAction_ResetInstance && context && context->params) {
            Params* params = static_cast<Params*>(*context->params);
            if (params) {
                params->effect_->reset(params->plugin_);
            }
        }
        return 0;
    }

private:
    void add_param(uint32_t index)
    {
        SyrupParam param {};
        effect_->param(plugin_, index, &param);
        std::string id;
        std::string name;
        effect_->param_id(plugin_, index, &id, write_string);
        effect_->param_name(plugin_, index, 31, &name, write_string);
        auto* created = new AAX_CParameter<double>(
            param.is_bypass ? cDefaultMasterBypassID : id.c_str(), AAX_CString(name.c_str()), param.initial,
            Taper(effect_, plugin_, index, param), Display(effect_, plugin_, index), param.is_automatable);
        for (const uint32_t limit : { 16u, 8u, 6u, 5u, 4u, 3u }) {
            std::string shortened;
            effect_->param_name(plugin_, index, limit, &shortened, write_string);
            created->AddShortenedName(AAX_CString(shortened.c_str()));
        }
        if (param.steps > 0) {
            created->SetNumberOfSteps(param.steps);
            created->SetType(AAX_eParameterType_Discrete);
        }
        mParameterManager.AddParameter(created);
    }

    static bool send_midi(void* node, uint32_t frame, const uint8_t* bytes, uint32_t length)
    {
        AAX_CMidiPacket packet {};
        packet.mTimestamp = frame;
        packet.mLength = length;
        std::memcpy(packet.mData, bytes, length < sizeof(packet.mData) ? length : sizeof(packet.mData));
        return static_cast<AAX_IMIDINode*>(node)->PostMIDIPacket(&packet) == AAX_SUCCESS;
    }

    SyrupTransport transport(AAX_IMIDINode* node) const
    {
        SyrupTransport state {};
        state.tempo = state.beats = state.bar_start = state.loop_start = state.loop_end = kUnknown;
        state.is_playing = -1;
        state.is_recording = is_recording_.load(std::memory_order_relaxed);
        AAX_ITransport* host = node ? node->GetTransport() : nullptr;
        if (!host) {
            return state;
        }
        bool flag = false;
        if (host->IsTransportPlaying(&flag) == AAX_SUCCESS) {
            state.is_playing = flag ? 1 : 0;
        }
        double tempo = 0.0;
        if (host->GetCurrentTempo(&tempo) == AAX_SUCCESS && tempo > 0.0) {
            state.tempo = tempo;
        }
        if (host->GetCurrentMeter(&state.meter_top, &state.meter_bottom) != AAX_SUCCESS) {
            state.meter_top = state.meter_bottom = 0;
        }
        int64_t ticks = 0;
        if (host->GetCurrentTickPosition(&ticks) == AAX_SUCCESS) {
            state.beats = static_cast<double>(ticks) / kTicksPerBeat;
        }
        state.has_samples = host->GetCurrentNativeSampleLocation(&state.samples) == AAX_SUCCESS;
        int32_t bar = 0;
        int32_t beat = 0;
        int64_t display = 0;
        if (state.has_samples && state.meter_bottom > 0 && !std::isnan(state.beats)
            && host->GetBarBeatPosition(&bar, &beat, &display, state.samples) == AAX_SUCCESS) {
            state.bar_start = state.beats - (beat - 1) * 4.0 / state.meter_bottom
                - static_cast<double>(display) / kDisplayTicksPerBeat;
        }
        int64_t start = 0;
        int64_t end = 0;
        if (host->GetCurrentLoopPosition(&flag, &start, &end) == AAX_SUCCESS && flag) {
            state.loop_start = static_cast<double>(start) / kTicksPerBeat;
            state.loop_end = static_cast<double>(end) / kTicksPerBeat;
        }
        return state;
    }

    void render(const Context& context)
    {
        SyrupBlock block {};
        block.inputs = context.inputs;
        block.outputs = context.outputs;
        block.frames = *context.frames > 0 ? static_cast<uint32_t>(*context.frames) : 0;
        block.state = *context.state;
        if (info_.has_sidechain && context.sidechain && *context.sidechain > 0) {
            block.sidechain = context.inputs[*context.sidechain];
        }
        if (info_.has_midi_input) {
            const AAX_CMidiStream* stream = context.midi_input->GetNodeBuffer();
            if (stream && stream->mBuffer) {
                block.midi = reinterpret_cast<const SyrupMidi*>(stream->mBuffer);
                block.midi_count = stream->mBufferSize;
            }
        }
        if (info_.has_midi_output) {
            block.midi_output = context.midi_output;
            block.send_midi = send_midi;
        }
        block.transport = transport(context.transport);
        const float reduction = effect_->render(plugin_, &block);
        if (info_.has_gain_reduction && *context.meters) {
            float& meter = (*context.meters)[0];
            meter = std::max(meter, reduction);
        }
    }

    /// Finds the layout that the host chose for this instance.
    AAX_Result prepare()
    {
        AAX_CSampleRate sample_rate = 0;
        const AAX_Result result = Controller()->GetSampleRate(&sample_rate);
        if (result != AAX_SUCCESS) {
            return result;
        }
        uint32_t latency = 0;
        if (!effect_->prepare(plugin_, sample_rate, &latency)) {
            return AAX_ERROR_NOT_INITIALIZED;
        }
        Controller()->SetSignalLatency(static_cast<int32_t>(latency));
        return AAX_SUCCESS;
    }

    bool find_layout(uint32_t* layout)
    {
        const uint32_t count = effect_->layout_count();
        if (is_offline_ || count == 1) {
            return true;
        }
        AAX_EStemFormat input = AAX_eStemFormat_None;
        AAX_EStemFormat output = AAX_eStemFormat_None;
        if (Controller()->GetInputStemFormat(&input) != AAX_SUCCESS
            || Controller()->GetOutputStemFormat(&output) != AAX_SUCCESS) {
            return false;
        }
        for (uint32_t index = 0; index < count; ++index) {
            SyrupInfo info {};
            if (effect_->info(index, &info) && input_stem(info) == static_cast<uint32_t>(input)
                && output_stem(info) == static_cast<uint32_t>(output)) {
                *layout = index;
                return true;
            }
        }
        return false;
    }

    const SyrupEffect* effect_ = nullptr;
    void* plugin_ = nullptr;
    mutable int32_t saved_length_ = 0;
    SyrupInfo info_ {};
    int64_t state_ = 0;
    bool is_offline_ = false;
    std::atomic<int8_t> is_recording_ { -1 };
};

Params* find_params(AAX_IEffectParameters* source)
{
    void* params = nullptr;
    uint32_t written = 0;
    if (source && source->GetCustomData(kParamsPointer, sizeof(params), &params, &written) == AAX_SUCCESS
        && written == sizeof(params)) {
        return static_cast<Params*>(params);
    }
    return nullptr;
}

class ClipProcessor : public AAX_CHostProcessor {
public:
    static AAX_IHostProcessor* AAX_CALLBACK create() { return new ClipProcessor; }

    ~ClipProcessor() override { close(); }

    AAX_Result Initialize(IACFUnknown* controller) override
    {
        const AAX_Result result = AAX_CHostProcessor::Initialize(controller);
        if (result != AAX_SUCCESS) {
            return result;
        }
        params_ = find_params(EffectParameters());
        if (!params_ || !effect().offline_open(plugin())) {
            params_ = nullptr;
            return AAX_ERROR_NOT_INITIALIZED;
        }
        return AAX_SUCCESS;
    }

    AAX_Result Uninitialize() override
    {
        close();
        return AAX_CHostProcessor::Uninitialize();
    }

    AAX_Result PreAnalyze(int32_t inputs, int32_t window) override { return prepare(inputs, window, true); }

    AAX_Result AnalyzeAudio(const float* const inputs[], int32_t count, int32_t* window) override
    {
        if (!params_ || !inputs || !window) {
            return AAX_ERROR_NULL_ARGUMENT;
        }
        const Step step(this, inputs, count, nullptr, 0, *window);
        return result(effect().offline_analyze(plugin(), position(), &step));
    }

    AAX_Result PostAnalyze() override
    {
        return params_ ? result(effect().offline_analyzed(plugin())) : AAX_ERROR_NULL_OBJECT;
    }

    AAX_Result PreRender(int32_t, int32_t outputs, int32_t window) override
    {
        return prepare(outputs, window, false);
    }

    AAX_Result RenderAudio(const float* const inputs[], int32_t input_count, float* const outputs[],
        int32_t output_count, int32_t* window) override
    {
        if (!params_ || !inputs || !outputs || !window) {
            return AAX_ERROR_NULL_ARGUMENT;
        }
        const Step step(this, inputs, input_count, outputs, output_count, *window);
        return result(effect().offline_render(plugin(), position(), &step));
    }

protected:
    AAX_Result TranslateOutputBounds(
        int64_t start, int64_t end, int64_t& output_start, int64_t& output_end) override
    {
        output_start = start;
        output_end = end;
        if (params_ && end > start) {
            const uint64_t frames
                = effect().offline_frames(plugin(), static_cast<uint64_t>(end - start), sample_rate());
            const uint64_t most = static_cast<uint64_t>(std::numeric_limits<int64_t>::max() - end);
            output_end = start + static_cast<int64_t>(std::min(frames, most));
        }
        return AAX_SUCCESS;
    }

private:
    struct Step : SyrupClip {
        Step(ClipProcessor* host, const float* const* inputs, int32_t input_count, float* const* outputs,
            int32_t output_count, int32_t frames)
            : SyrupClip { inputs, outputs, host, read, size(input_count), size(output_count), size(frames) }
        {
        }
    };

    static uint32_t size(int32_t value) { return value > 0 ? static_cast<uint32_t>(value) : 0; }
    static AAX_Result result(bool is_done) { return is_done ? AAX_SUCCESS : AAX_ERROR_PLUGIN_BEGIN; }

    static uint32_t read(const SyrupClip* clip, uint64_t position, uint32_t frames)
    {
        int32_t count = static_cast<int32_t>(frames);
        const AAX_Result result = static_cast<ClipProcessor*>(clip->host)->GetAudio(
            clip->inputs, static_cast<int32_t>(clip->input_count), static_cast<int64_t>(position), &count);
        return result == AAX_SUCCESS ? size(count) : 0;
    }

    AAX_Result prepare(int32_t channels, int32_t window, bool is_analysis)
    {
        if (!params_) {
            return AAX_ERROR_NULL_OBJECT;
        }
        const int64_t frames = std::max<int64_t>(GetInputRange(), 0);
        const SyrupClipSetup setup { sample_rate(), static_cast<uint64_t>(frames), size(channels), size(window) };
        return result(effect().offline_prepare(plugin(), &setup, is_analysis));
    }

    double sample_rate()
    {
        AAX_CSampleRate rate = 0;
        return Controller()->GetSampleRate(&rate) == AAX_SUCCESS ? rate : 0.0;
    }

    void close()
    {
        if (params_) {
            effect().offline_close(plugin());
            params_ = nullptr;
        }
    }

    uint64_t position() const { return static_cast<uint64_t>(std::max<int64_t>(GetLocation(), 0)); }
    const SyrupEffect& effect() const { return *params_->effect(); }
    void* plugin() const { return params_->plugin(); }

    Params* params_ = nullptr;
};

class Window : public AAX_CEffectGUI {
public:
    static AAX_IEffectGUI* AAX_CALLBACK create() { return new Window; }

    ~Window() override { close(); }

    AAX_Result GetViewSize(AAX_Point* size) const override
    {
        if (!size) {
            return AAX_ERROR_NULL_ARGUMENT;
        }
        if (!params_) {
            return AAX_ERROR_NULL_OBJECT;
        }
        uint32_t width = 0;
        uint32_t height = 0;
        params_->effect()->editor_size(params_->plugin(), &width, &height);
        *size = AAX_Point(static_cast<float>(height), static_cast<float>(width));
        return AAX_SUCCESS;
    }

#if AAX_SDK_VERSION >= 0x020A
    AAX_Result UpdateScalingFactor(IACFUnknown*, float scale) override
    {
        if (!params_ || !GetViewContainer() || !params_->effect()->editor_scale(params_->plugin(), scale)) {
            return AAX_ERROR_UNIMPLEMENTED;
        }
        AAX_Point size;
        GetViewSize(&size);
        return GetViewContainer()->SetViewSize(size);
    }
#endif

protected:
    void CreateViewContents() override
    {
        Params* found = find_params(GetEffectParameters());
        if (found && found->effect()->editor_create(found->plugin())) {
            params_ = found;
        }
    }

    void CreateViewContainer() override
    {
        void* parent = GetViewContainerPtr();
        if (!params_ || !parent) {
            return;
        }
#if AAX_SDK_VERSION >= 0x020A
        float scale = 0.0f;
        if (GetViewContainer()->GetScalingFactor(&scale) == AAX_SUCCESS && scale > 0.0f) {
            params_->effect()->editor_scale(params_->plugin(), scale);
        }
#endif
        const SyrupEditorHost host { params_, this, edit, resize };
        params_->effect()->editor_open(params_->plugin(), parent, &host);
    }

    void DeleteViewContainer() override { close(); }

private:
    static void edit(void* params, uint32_t index, uint32_t kind, double normalized)
    {
        static_cast<Params*>(params)->edit(index, kind, normalized);
    }

    static bool resize(void* window, uint32_t width, uint32_t height)
    {
        AAX_IViewContainer* container = static_cast<Window*>(window)->GetViewContainer();
        AAX_Point size(static_cast<float>(height), static_cast<float>(width));
        return container && container->SetViewSize(size) == AAX_SUCCESS;
    }

    void close()
    {
        if (params_) {
            params_->effect()->editor_close(params_->plugin());
        }
    }

    Params* params_ = nullptr;
};

class Steps {
public:
    void operator=(AAX_Result result)
    {
        if (result_ == AAX_SUCCESS) {
            result_ = result;
        }
    }
    AAX_Result result() const { return result_; }

private:
    AAX_Result result_ = AAX_SUCCESS;
};

AAX_Result describe_component(AAX_IEffectDescriptor* descriptor, const SyrupInfo& info)
{
    AAX_IComponentDescriptor* component = descriptor->NewComponentDescriptor();
    if (!component) {
        return AAX_ERROR_NULL_OBJECT;
    }
    Steps step;
    const auto unused = [&](AAX_CFieldIndex field) {
        step = component->AddPrivateData(field, sizeof(void*), AAX_ePrivateDataOptions_DefaultOptions);
    };
    step = component->AddAudioIn(AAX_FIELD_INDEX(Context, inputs));
    step = component->AddAudioOut(AAX_FIELD_INDEX(Context, outputs));
    step = component->AddAudioBufferLength(AAX_FIELD_INDEX(Context, frames));
    if (info.has_sidechain) {
        step = component->AddSideChainIn(AAX_FIELD_INDEX(Context, sidechain));
    } else {
        unused(AAX_FIELD_INDEX(Context, sidechain));
    }
    step = component->AddDataInPort(AAX_FIELD_INDEX(Context, state), sizeof(int64_t));
    step = component->AddPrivateData(
        AAX_FIELD_INDEX(Context, params), sizeof(void*), AAX_ePrivateDataOptions_DefaultOptions);
    if (info.has_midi_input) {
        step = component->AddMIDINode(
            AAX_FIELD_INDEX(Context, midi_input), AAX_eMIDINodeType_LocalInput, "MIDI In", 0xffff);
    } else {
        unused(AAX_FIELD_INDEX(Context, midi_input));
    }
    if (info.has_midi_output) {
        step = component->AddMIDINode(
            AAX_FIELD_INDEX(Context, midi_output), AAX_eMIDINodeType_LocalOutput, "MIDI Out", 0xffff);
    } else {
        unused(AAX_FIELD_INDEX(Context, midi_output));
    }
    step = component->AddMIDINode(
        AAX_FIELD_INDEX(Context, transport), AAX_eMIDINodeType_Transport, "Transport", 0xffff);
    if (info.has_gain_reduction) {
        step = component->AddMeters(AAX_FIELD_INDEX(Context, meters), &kGainReduction, 1);
    } else {
        unused(AAX_FIELD_INDEX(Context, meters));
    }

    AAX_IPropertyMap* properties = component->NewPropertyMap();
    if (!properties) {
        return AAX_ERROR_NULL_OBJECT;
    }
    const auto set = [&](AAX_EProperty property, uint32_t value) {
        step = properties->AddProperty(property, static_cast<AAX_CPropertyValue>(value));
    };
    set(AAX_eProperty_ManufacturerID, info.manufacturer);
    set(AAX_eProperty_ProductID, info.product);
    if (info.native != 0) {
        set(AAX_eProperty_PlugInID_Native, info.native);
    }
    if (info.audiosuite != 0 && info.offline == kLiveOnly) {
        set(AAX_eProperty_PlugInID_AudioSuite, info.audiosuite);
    }
    set(AAX_eProperty_InputStemFormat, input_stem(info));
    set(AAX_eProperty_OutputStemFormat, output_stem(info));
    set(AAX_eProperty_CanBypass, info.has_bypass);
    set(AAX_eProperty_Constraint_Location, AAX_eConstraintLocationMask_DataModel);
    set(AAX_eProperty_UsesTransport, 1);
    if (info.has_sidechain) {
        set(AAX_eProperty_SupportsSideChainInput, 1);
    }
    if (info.has_midi_input) {
        set(AAX_eProperty_Constraint_MultiMonoSupport, 0);
    }
    step = component->AddProcessProc_Native<Context>(Params::process, properties, Params::initialize);
    step = descriptor->AddComponent(component);
    return step.result();
}

AAX_Result describe_offline(AAX_IEffectDescriptor* descriptor, AAX_IPropertyMap* properties, const SyrupInfo& info)
{
    Steps step;
    const auto set = [&](AAX_EProperty property, uint32_t value) {
        step = properties->AddProperty(property, static_cast<AAX_CPropertyValue>(value));
    };
    set(AAX_eProperty_ManufacturerID, info.manufacturer);
    set(AAX_eProperty_ProductID, info.product);
    set(AAX_eProperty_PlugInID_AudioSuite, info.audiosuite);
    set(AAX_eProperty_NumberOfInputs, std::max(info.inputs, 1u));
    set(AAX_eProperty_NumberOfOutputs, std::max(info.outputs, 1u));
    set(AAX_eProperty_UsesRandomAccess, 1);
    if (info.offline == kOptionalAnalysis) {
        set(AAX_eProperty_OptionalAnalysis, 1);
    } else if (info.offline == kRequiredAnalysis) {
        set(AAX_eProperty_RequiresAnalysis, 1);
    }
    step = descriptor->AddProcPtr(
        reinterpret_cast<void*>(ClipProcessor::create), kAAX_ProcPtrID_Create_HostProcessor);
    return step.result();
}

AAX_Result describe(AAX_ICollection* collection, const SyrupEffect& effect, bool is_offline)
{
    std::vector<SyrupInfo> layouts(effect.layout_count());
    for (uint32_t index = 0; index < layouts.size(); ++index) {
        if (!effect.info(index, &layouts[index])) {
            return AAX_ERROR_NULL_OBJECT;
        }
    }
    SyrupInfo info = layouts.at(0);
    AAX_IEffectDescriptor* descriptor = collection->NewDescriptor();
    if (!descriptor) {
        return AAX_ERROR_NULL_OBJECT;
    }
    Steps step;
    for (const uint32_t limit : { 31u, 16u, 8u, 4u }) {
        step = descriptor->AddName(effect_text(effect, kName, limit).c_str());
    }
    step = descriptor->AddCategory(info.category);
    for (const SyrupInfo& layout : layouts) {
        if (is_offline) {
            info.inputs = std::max(info.inputs, layout.inputs);
            info.outputs = std::max(info.outputs, layout.outputs);
        } else {
            step = describe_component(descriptor, layout);
        }
    }
    step = descriptor->AddProcPtr(
        reinterpret_cast<void*>(Params::create), kAAX_ProcPtrID_Create_EffectParameters);
    step = descriptor->AddProcPtr(reinterpret_cast<void*>(Window::create), kAAX_ProcPtrID_Create_EffectGUI);
    step = descriptor->AddResourceInfo(AAX_eResourceType_PageTable, kPageTables);
    if (info.has_gain_reduction && !is_offline) {
        AAX_IPropertyMap* meter = descriptor->NewPropertyMap();
        if (!meter) {
            return AAX_ERROR_NULL_OBJECT;
        }
        step = meter->AddProperty(AAX_eProperty_Meter_Type, AAX_eMeterType_CLGain);
        step = meter->AddProperty(AAX_eProperty_Meter_Orientation, AAX_eMeterOrientation_TopRight);
        step = descriptor->AddMeterDescription(kGainReduction, "Gain Reduction", meter);
    }
    if (AAX_IPropertyMap* properties = descriptor->NewPropertyMap()) {
        step = properties->AddProperty(AAX_eProperty_RequiresChunkCallsOnMainThread, 1);
        if (is_offline) {
            step = describe_offline(descriptor, properties, info);
        } else {
            step = properties->AddProperty(AAX_eProperty_UsesTransport, 1);
        }
#if SYRUP_HAS_TRANSPORT_STATE
        step = properties->AddProperty(AAX_eProperty_ObservesTransportState, 1);
#endif
        step = descriptor->SetProperties(properties);
    }
    const std::string id = effect_text(effect, kId, 255) + (is_offline ? kOfflineSuffix : "");
    step = collection->AddEffect(id.c_str(), descriptor);
    return step.result();
}

template <typename Run>
ACFRESULT contain(Run run)
{
    try {
        return run();
    } catch (...) {
        return ACF_E_UNEXPECTED;
    }
}

}

AAX_Result GetEffectDescriptions(AAX_ICollection* collection)
{
    if (!collection || g_effect_count == 0) {
        return AAX_ERROR_NULL_OBJECT;
    }
    Steps step;
    for (size_t index = 0; index < g_effect_count; ++index) {
        const SyrupEffect& effect = g_effects[index];
        SyrupInfo info {};
        if (!effect.info(0, &info)) {
            return AAX_ERROR_NULL_OBJECT;
        }
        const bool has_offline = info.offline != kLiveOnly && info.audiosuite != 0;
        if (info.native != 0 || !has_offline) {
            step = describe(collection, effect, false);
        }
        if (has_offline) {
            step = describe(collection, effect, true);
        }
    }
    const SyrupEffect& first = g_effects[0];
    SyrupInfo info {};
    if (!first.info(0, &info)) {
        return AAX_ERROR_NULL_OBJECT;
    }
    step = collection->SetManufacturerName(effect_text(first, kVendor, 31).c_str());
    for (const uint32_t limit : { 31u, 16u, 8u, 4u }) {
        step = collection->AddPackageName(effect_text(first, kName, limit).c_str());
    }
    step = collection->SetPackageVersion(info.version);
    return step.result();
}

extern "C" {

ACFRESULT syrup_aax_register_plugin(
    const SyrupEffect* effects, size_t count, IACFUnknown* host, IACFPluginDefinition** definition)
{
    g_effects = effects;
    g_effect_count = count;
    return contain([&] { return AAXRegisterPlugin(host, definition); });
}

ACFRESULT syrup_aax_register_component(
    IACFUnknown* host, acfUInt32 index, IACFComponentDefinition** definition)
{
    return contain([&] { return AAXRegisterComponent(host, index, definition); });
}

ACFRESULT syrup_aax_get_class_factory(IACFUnknown* host, const acfCLSID* id, const acfIID* kind, void** out)
{
    return contain([&] { return AAXGetClassFactory(host, *id, *kind, out); });
}

ACFRESULT syrup_aax_can_unload_now(IACFUnknown* host)
{
    return contain([&] { return AAXCanUnloadNow(host); });
}

ACFRESULT syrup_aax_startup(IACFUnknown* host)
{
    return contain([&] { return AAXStartup(host); });
}

ACFRESULT syrup_aax_shutdown(IACFUnknown* host)
{
    return contain([&] { return AAXShutdown(host); });
}

ACFRESULT syrup_aax_get_sdk_version(acfUInt64* version)
{
    return contain([&] { return AAXGetSDKVersion(version); });
}

}
