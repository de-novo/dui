// Generated from `src` by `page-objects`. Do not edit.
/* oxlint-disable */
import { readArtifact, servedContentType } from '../host/artifacts.mjs';
import { endRun } from '../host/memory.mts';
import { servedMode } from '../host/options.mts';
import { define, window } from '../host/sandbox.mjs';
import { answerParts } from '../network/declared-answer.mts';
import { localRequestFile } from '../network/fetch.mts';
import { network } from '../network/ledger.mts';
import { observingReplay } from '../network/replay-requests.mts';
import { credentialedRequest, graphqlEvidenceFor, ineligibleRemoteRequestReason, pendingRemoteRequest, requestBodyText } from '../network/request-facts.mts';
import { recordStateFailure, requestsFail } from '../network/request-mode.mts';
import { declaredResource, recordedFields } from '../network/responses.mts';
import { absoluteRequestUrl, executedOrigin, remoteResourceEntry } from '../network/served-resources.mts';
import { abortWaiting } from '../network/waiting-request.mts';
import { corsDecision, remoteBodyBytes } from '../remote-rules.mjs';
import { rules, putUnits, resourceResult, networkRules } from '../worker-rules.mts';
import { MIMEType } from 'whatwg-mimetype';


/**
 * Whether a call of the page trapped. The stack of this module can then be used up, so the host ends
 * the run, not Rust.
 * @returns {boolean}
 */
export function hasLostCall() {
    const ret = wasm.hasLostCall();
    return ret !== 0;
}

/**
 * Installs the interfaces on the window of the document.
 */
export function installXhr() {
    const ret = wasm.installXhr();
    if (ret[1]) {
        throw takeFromExternrefTable0(ret[0]);
    }
}
function __wbg_get_imports() {
    const import0 = {
        __proto__: null,
        __wbg_String_84bf419d4a7f1a16: function() { return handleError(function (arg0) {
            const ret = String(arg0);
            return ret;
        }, arguments); },
        __wbg___wbindgen_is_falsy_d864b623500ae65d: function(arg0) {
            const ret = !arg0;
            return ret;
        },
        __wbg___wbindgen_is_function_741ff2bb612836f5: function(arg0) {
            const ret = typeof(arg0) === 'function';
            return ret;
        },
        __wbg___wbindgen_is_null_c22311b1cc228e3a: function(arg0) {
            const ret = arg0 === null;
            return ret;
        },
        __wbg___wbindgen_is_null_or_undefined_fb96af93c75460ae: function(arg0) {
            const ret = arg0 == null;
            return ret;
        },
        __wbg___wbindgen_is_object_8b968c3ab8e96595: function(arg0) {
            const val = arg0;
            const ret = typeof(val) === 'object' && val !== null;
            return ret;
        },
        __wbg___wbindgen_is_string_fc456fee5d3317de: function(arg0) {
            const ret = typeof(arg0) === 'string';
            return ret;
        },
        __wbg___wbindgen_is_undefined_be5b34249ff1fc15: function(arg0) {
            const ret = arg0 === undefined;
            return ret;
        },
        __wbg___wbindgen_number_get_934b640d0889af78: function(arg0, arg1) {
            const obj = arg1;
            const ret = typeof(obj) === 'number' ? obj : undefined;
            getDataViewMemory0().setFloat64((arg0 >>> 0) + 8 * 1, isLikeNone(ret) ? 0 : ret, true);
            getDataViewMemory0().setInt32((arg0 >>> 0) + 4 * 0, !isLikeNone(ret), true);
        },
        __wbg___wbindgen_string_get_7ce8eee7fd327545: function(arg0, arg1) {
            const obj = arg1;
            const ret = typeof(obj) === 'string' ? obj : undefined;
            var ptr1 = isLikeNone(ret) ? 0 : passStringToWasm0(ret, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
            var len1 = WASM_VECTOR_LEN;
            getDataViewMemory0().setInt32((arg0 >>> 0) + 4 * 1, len1, true);
            getDataViewMemory0().setInt32((arg0 >>> 0) + 4 * 0, ptr1, true);
        },
        __wbg___wbindgen_throw_4c88d8bf264fd984: function(arg0, arg1) {
            var v0 = getCachedStringFromWasm0(arg0, arg1);
            throw new Error(v0);
        },
        __wbg___wbindgen_try_into_number_635ce1fc4289291e: function(arg0) {
            let result;
            try { result = +arg0 } catch (e) { result = e }
            const ret = result;
            return ret;
        },
        __wbg__wbg_cb_unref_09736879a3f67559: function(arg0) {
            arg0._wbg_cb_unref();
        },
        __wbg_abortWaiting_80cfa7985dc1cd3a: function() { return handleError(function (arg0) {
            const ret = abortWaiting(arg0);
            return ret;
        }, arguments); },
        __wbg_absoluteRequestUrl_d690be6432d7289a: function() { return handleError(function (arg0) {
            const ret = absoluteRequestUrl(arg0);
            return ret;
        }, arguments); },
        __wbg_answerParts_84888c5b43351236: function() { return handleError(function (arg0, arg1) {
            const ret = answerParts(arg0, arg1);
            return ret;
        }, arguments); },
        __wbg_apply_3a6dd72418843288: function() { return handleError(function (arg0, arg1, arg2, arg3) {
            try {
                var state0 = {a: arg0, b: arg1};
                var cb0 = () => {
                    const a = state0.a;
                    state0.a = 0;
                    try {
                        return wasm_bindgen_0000000000000000___convert__closures_____invoke_______true_(a, state0.b, );
                    } finally {
                        state0.a = a;
                    }
                };
                const ret = Reflect.apply(cb0, arg2, arg3);
                return ret;
            } finally {
                state0.a = 0;
            }
        }, arguments); },
        __wbg_apply_bfe2b07b146427e2: function() { return handleError(function (arg0, arg1, arg2) {
            const ret = arg0.apply(arg1, arg2);
            return ret;
        }, arguments); },
        __wbg_assign_6b6bb30388088072: function(arg0, arg1) {
            const ret = Object.assign(arg0, arg1);
            return ret;
        },
        __wbg_call_a410eb4b59ed5965: function() { return handleError(function (arg0, arg1, arg2) {
            const ret = arg0.call(arg1, arg2);
            return ret;
        }, arguments); },
        __wbg_captureStackTrace_68e3b2ad1f6a8e9d: function() { return handleError(function (arg0, arg1) {
            Error.captureStackTrace(arg0, arg1);
        }, arguments); },
        __wbg_charCodeAt_851946d8f1279e11: function(arg0, arg1) {
            const ret = arg0.charCodeAt(arg1 >>> 0);
            return ret;
        },
        __wbg_concat_3d00c6c70212d5c4: function(arg0, arg1) {
            const ret = arg0.concat(arg1);
            return ret;
        },
        __wbg_construct_0a18aae38dd14b1c: function() { return handleError(function (arg0, arg1, arg2) {
            const ret = Reflect.construct(arg0, arg1, arg2);
            return ret;
        }, arguments); },
        __wbg_construct_8670bb4c2b062969: function() { return handleError(function (arg0, arg1) {
            const ret = Reflect.construct(arg0, arg1);
            return ret;
        }, arguments); },
        __wbg_corsDecision_e0eb500016c4d85c: function() { return handleError(function (arg0, arg1, arg2) {
            const ret = corsDecision(arg0, arg1, arg2);
            return ret;
        }, arguments); },
        __wbg_create_8853e9d4d0f625e5: function(arg0) {
            const ret = Object.create(arg0);
            return ret;
        },
        __wbg_credentialedRequest_2a29ab89db84032f: function() { return handleError(function (arg0, arg1, arg2) {
            var v0 = getCachedStringFromWasm0(arg0, arg1);
            const ret = credentialedRequest(v0, arg2);
            return ret;
        }, arguments); },
        __wbg_declaredResource_0552a934ed1c715a: function() { return handleError(function (arg0, arg1) {
            const ret = declaredResource(arg0, arg1);
            return ret;
        }, arguments); },
        __wbg_decode_a6c51058c35767a1: function() { return handleError(function (arg0, arg1) {
            const ret = arg0.decode(arg1);
            return ret;
        }, arguments); },
        __wbg_defineProperty_2a218dbe4af87b65: function() { return handleError(function (arg0, arg1, arg2) {
            const ret = Reflect.defineProperty(arg0, arg1, arg2);
            return ret;
        }, arguments); },
        __wbg_define_423dcc3d775070ec: function() { return handleError(function (arg0, arg1, arg2) {
            var v0 = getCachedStringFromWasm0(arg0, arg1);
            define(v0, arg2);
        }, arguments); },
        __wbg_delete_e0bbcae7b4b2b303: function(arg0, arg1) {
            const ret = arg0.delete(arg1);
            return ret;
        },
        __wbg_dispatchEvent_fa64c4d037786168: function() { return handleError(function (arg0, arg1) {
            const ret = arg0.dispatchEvent(arg1);
            return ret;
        }, arguments); },
        __wbg_dui_fetch_fallback_090f2cf4b56e3562: function() { return handleError(function (arg0, arg1, arg2, arg3, arg4) {
            const ret = rules.dui_fetch_fallback(arg0 !== 0, arg1 !== 0, arg2 !== 0, arg3 !== 0, arg4 !== 0);
            return ret;
        }, arguments); },
        __wbg_dui_resource_remote_651fc4b7a17ad856: function() { return handleError(function (arg0) {
            const ret = rules.dui_resource_remote(arg0 !== 0);
            return ret;
        }, arguments); },
        __wbg_endRun_b072a560fe1351bd: function(arg0, arg1, arg2) {
            var v0 = getCachedStringFromWasm0(arg0, arg1);
            endRun(v0, arg2);
        },
        __wbg_executedOrigin_71c28fb388b21389: function() { return handleError(function () {
            const ret = executedOrigin();
            return ret;
        }, arguments); },
        __wbg_from_eac91875c8a5ffa4: function(arg0) {
            const ret = Array.from(arg0);
            return ret;
        },
        __wbg_get_2080c49015e35254: function() { return handleError(function (arg0, arg1) {
            const ret = Reflect.get(arg0, arg1);
            return ret;
        }, arguments); },
        __wbg_get_21b333c469c90fb3: function(arg0, arg1, arg2) {
            var v0 = getCachedStringFromWasm0(arg1, arg2);
            const ret = arg0.get(v0);
            return isLikeNone(ret) ? 0 : addToExternrefTable0(ret);
        },
        __wbg_get_5a56f48743fb2971: function(arg0, arg1) {
            const ret = arg0.get(arg1);
            return ret;
        },
        __wbg_get_69a1ae6cfbf20256: function(arg0, arg1) {
            const ret = arg0.get(arg1);
            return ret;
        },
        __wbg_get_d7176cfb76d71114: function(arg0, arg1) {
            const ret = arg0[arg1 >>> 0];
            return ret;
        },
        __wbg_get_index_ff57aa2f75d9456b: function(arg0, arg1) {
            const ret = arg0[arg1 >>> 0];
            return ret;
        },
        __wbg_get_unchecked_e6325ad374eff861: function(arg0, arg1) {
            const ret = arg0[arg1 >>> 0];
            return ret;
        },
        __wbg_graphqlEvidenceFor_80eff95460e82e8f: function() { return handleError(function (arg0, arg1, arg2) {
            const ret = graphqlEvidenceFor(arg0, arg1, arg2);
            return ret;
        }, arguments); },
        __wbg_has_9da6a6123c539316: function(arg0, arg1) {
            const ret = arg0.has(arg1);
            return ret;
        },
        __wbg_ineligibleRemoteRequestReason_358f6f211dd7a9a4: function() { return handleError(function (arg0, arg1) {
            const ret = ineligibleRemoteRequestReason(arg0, arg1);
            return ret;
        }, arguments); },
        __wbg_instanceof_RuntimeError_bd5fef6c1f174756: function(arg0) {
            let result;
            try {
                result = arg0 instanceof WebAssembly.RuntimeError;
            } catch (_) {
                result = false;
            }
            const ret = result;
            return ret;
        },
        __wbg_instanceof_Uint8Array_d7aeb0dcb3108fea: function(arg0) {
            let result;
            try {
                result = arg0 instanceof Uint8Array;
            } catch (_) {
                result = false;
            }
            const ret = result;
            return ret;
        },
        __wbg_isHTML_ad071c7e9d229343: function(arg0) {
            const ret = arg0.isHTML();
            return ret;
        },
        __wbg_isXML_c00fd88721b74540: function(arg0) {
            const ret = arg0.isXML();
            return ret;
        },
        __wbg_join_0eb3fa0210561997: function(arg0, arg1, arg2) {
            var v0 = getCachedStringFromWasm0(arg1, arg2);
            const ret = arg0.join(v0);
            return ret;
        },
        __wbg_length_186163212ffe79c3: function(arg0) {
            const ret = arg0.length;
            return ret;
        },
        __wbg_length_b03a0fabb109b1e9: function(arg0) {
            const ret = arg0.length;
            return ret;
        },
        __wbg_length_e83e819f48c774e4: function(arg0) {
            const ret = arg0.length;
            return ret;
        },
        __wbg_localRequestFile_852cc9ac76421485: function() { return handleError(function (arg0, arg1) {
            const ret = localRequestFile(arg0, arg1);
            return ret;
        }, arguments); },
        __wbg_new_02a12cbe3db795af: function() {
            const ret = new WeakMap();
            return ret;
        },
        __wbg_new_37eb45aaf5eeb820: function() {
            const ret = new Array();
            return ret;
        },
        __wbg_new_4ce6321e012c05f6: function(arg0) {
            const ret = new FinalizationRegistry(arg0);
            return ret;
        },
        __wbg_new_59dd4bd4d4ec30ee: function() { return handleError(function (arg0) {
            const ret = new Headers(arg0);
            return ret;
        }, arguments); },
        __wbg_new_851f287e78cd660a: function(arg0, arg1) {
            const ret = new Proxy(arg0, arg1);
            return ret;
        },
        __wbg_new_a1f5289cb8f44357: function() {
            const ret = new WeakMap();
            return ret;
        },
        __wbg_new_bef0016c2cb232f5: function() { return handleError(function (arg0) {
            const ret = new TextDecoder(arg0);
            return ret;
        }, arguments); },
        __wbg_new_cd4348290afae586: function() {
            const ret = new Object();
            return ret;
        },
        __wbg_new_with_length_01b143a7e5dd5a3e: function(arg0) {
            const ret = new Uint8Array(arg0 >>> 0);
            return ret;
        },
        __wbg_of_027eb15371aac932: function(arg0) {
            const ret = Array.of(arg0);
            return ret;
        },
        __wbg_parameters_6cb14f5d6b313b61: function(arg0) {
            const ret = arg0.parameters;
            return ret;
        },
        __wbg_parse_e21fc34402bb2825: function() { return handleError(function (arg0) {
            const ret = MIMEType.parse(arg0);
            return isLikeNone(ret) ? 0 : addToExternrefTable0(ret);
        }, arguments); },
        __wbg_pendingRemoteRequest_dd1e33fcf1f4278f: function() { return handleError(function (arg0, arg1, arg2, arg3, arg4) {
            var v0 = getCachedStringFromWasm0(arg0, arg1);
            const ret = pendingRemoteRequest(v0, arg2, arg3, arg4);
            return ret;
        }, arguments); },
        __wbg_push_c9f4893fc209f768: function(arg0, arg1) {
            const ret = arg0.push(arg1);
            return ret;
        },
        __wbg_push_ddb4ef22b70efaf5: function() { return handleError(function (arg0) {
            const ret = network.failed.push(arg0);
            return ret;
        }, arguments); },
        __wbg_push_e2764e7a66433d4e: function() { return handleError(function (arg0) {
            const ret = network.answered.push(arg0);
            return ret;
        }, arguments); },
        __wbg_putUnits_7b4875e92684da03: function() { return handleError(function (arg0) {
            putUnits(arg0);
        }, arguments); },
        __wbg_queueMicrotask_e190cf45e5c51edf: function(arg0) {
            queueMicrotask(arg0);
        },
        __wbg_readArtifact_cc270aa04290346e: function() { return handleError(function (arg0) {
            const ret = readArtifact(arg0);
            return ret;
        }, arguments); },
        __wbg_recordStateFailure_89d71d927ff746b3: function() { return handleError(function (arg0, arg1, arg2, arg3, arg4) {
            var v0 = getCachedStringFromWasm0(arg0, arg1);
            recordStateFailure(v0, arg2, arg3, arg4);
        }, arguments); },
        __wbg_recordedFields_0190b2cb6bbdcfd1: function() { return handleError(function (arg0, arg1, arg2) {
            const ret = recordedFields(arg0, arg1, arg2 !== 0);
            return ret;
        }, arguments); },
        __wbg_register_edc6ce70d3bceb30: function(arg0, arg1, arg2) {
            arg0.register(arg1, arg2);
        },
        __wbg_remoteBodyBytes_311591598715266a: function() { return handleError(function (arg0) {
            const ret = remoteBodyBytes(arg0);
            return isLikeNone(ret) ? 0 : addToExternrefTable0(ret);
        }, arguments); },
        __wbg_remoteResourceEntry_e1e98cdfcc5d33b9: function() { return handleError(function (arg0) {
            const ret = remoteResourceEntry(arg0);
            return ret;
        }, arguments); },
        __wbg_requestBodyText_331d49f7e7c34c3f: function() { return handleError(function (arg0) {
            const ret = requestBodyText(arg0);
            return ret;
        }, arguments); },
        __wbg_resourceResult_9ce7d5257fe0533a: function() { return handleError(function (arg0, arg1) {
            const ret = resourceResult(arg1);
            const ptr1 = passStringToWasm0(ret, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
            const len1 = WASM_VECTOR_LEN;
            getDataViewMemory0().setInt32((arg0 >>> 0) + 4 * 1, len1, true);
            getDataViewMemory0().setInt32((arg0 >>> 0) + 4 * 0, ptr1, true);
        }, arguments); },
        __wbg_servedContentType_301e56cce3d72037: function() { return handleError(function (arg0) {
            const ret = servedContentType(arg0);
            return ret;
        }, arguments); },
        __wbg_setPrototypeOf_5ac82897eb92b5d9: function() { return handleError(function (arg0, arg1) {
            const ret = Reflect.setPrototypeOf(arg0, arg1);
            return ret;
        }, arguments); },
        __wbg_set_2793479888329cb6: function() { return handleError(function (arg0, arg1, arg2) {
            const ret = Reflect.set(arg0, arg1, arg2);
            return ret;
        }, arguments); },
        __wbg_set_47da066790b70c3b: function(arg0, arg1, arg2, arg3) {
            var v0 = getCachedStringFromWasm0(arg1, arg2);
            arg0.set(v0, arg3);
        },
        __wbg_set_c54db956e8b63026: function(arg0, arg1, arg2) {
            const ret = arg0.set(arg1, arg2);
            return ret;
        },
        __wbg_set_ebeb60315d315968: function(arg0, arg1, arg2) {
            arg0.set(arg1, arg2);
        },
        __wbg_split_dd4b4fd9880ebd3c: function(arg0, arg1, arg2) {
            var v0 = getCachedStringFromWasm0(arg1, arg2);
            const ret = arg0.split(v0);
            return ret;
        },
        __wbg_startsWith_0d733df92dc7f5cd: function(arg0, arg1, arg2, arg3) {
            var v0 = getCachedStringFromWasm0(arg1, arg2);
            const ret = arg0.startsWith(v0, arg3 >>> 0);
            return ret;
        },
        __wbg_static_accessor_ERRORS_9d6d3bc124291e3f: function() {
            const ret = Error;
            return ret;
        },
        __wbg_static_accessor_FAIL_5e70c54afecd1194: function() {
            const ret = requestsFail;
            return ret;
        },
        __wbg_static_accessor_FALLBACK_2a6bf08234995b7b: function() {
            const ret = networkRules.fallback;
            return ret;
        },
        __wbg_static_accessor_OBSERVING_c7953d301d0634c0: function() {
            const ret = observingReplay;
            return ret;
        },
        __wbg_static_accessor_SERVED_a933e3e4bf77114d: function() {
            const ret = servedMode;
            return ret;
        },
        __wbg_static_accessor_WINDOW_fa222b448eeaa7d4: function() {
            const ret = window;
            return ret;
        },
        __wbg_toStringTag_1bdd39ac5d866229: function() {
            const ret = Symbol.toStringTag;
            return ret;
        },
        __wbg_toUpperCase_8d865f6da46a9311: function(arg0) {
            const ret = arg0.toUpperCase();
            return ret;
        },
        __wbindgen_generic_0000000000000001: function(arg0, arg1) {
            // Cast intrinsic for `Closure(Closure { owned: true, function: Function { arguments: [Externref, Externref, Externref], shim_idx: 4, ret: Result(Externref), inner_ret: Some(Result(Externref)) }, mutable: false }) -> Externref`.
            const ret = makeClosure(arg0, arg1, wasm_bindgen_0000000000000000___convert__closures_____invoke___wasm_bindgen_0000000000000000___JsValue__wasm_bindgen_0000000000000000___JsValue__wasm_bindgen_0000000000000000___JsValue__core_6a51abefd5362b2___result__Result_wasm_bindgen_0000000000000000___JsValue__wasm_bindgen_0000000000000000___JsValue___true_);
            return ret;
        },
        __wbindgen_generic_0000000000000002: function(arg0, arg1) {
            // Cast intrinsic for `Closure(Closure { owned: true, function: Function { arguments: [U32], shim_idx: 12, ret: Unit, inner_ret: Some(Unit) }, mutable: false }) -> Externref`.
            const ret = makeClosure(arg0, arg1, wasm_bindgen_0000000000000000___convert__closures_____invoke___u32______true_);
            return ret;
        },
        __wbindgen_generic_0000000000000003: function(arg0, arg1) {
            // Cast intrinsic for `Closure(Closure { owned: true, function: Function { arguments: [], shim_idx: 10, ret: Result(Externref), inner_ret: Some(Result(Externref)) }, mutable: true }) -> Externref`.
            const ret = makeMutClosure(arg0, arg1, wasm_bindgen_0000000000000000___convert__closures_____invoke___core_6a51abefd5362b2___result__Result_wasm_bindgen_0000000000000000___JsValue__wasm_bindgen_0000000000000000___JsValue___true_);
            return ret;
        },
        __wbindgen_generic_0000000000000004: function(arg0) {
            // Cast intrinsic for `F64 -> Externref`.
            const ret = arg0;
            return ret;
        },
        __wbindgen_generic_0000000000000005: function(arg0, arg1) {
            var v0 = getCachedStringFromWasm0(arg0, arg1);
            // Cast intrinsic for `Ref(CachedString) -> Externref`.
            const ret = v0;
            return ret;
        },
        __wbindgen_init_externref_table: function() {
            const table = wasm.__wbindgen_externrefs;
            table.set(0, undefined);
            table.set(1024, undefined);
            table.set(1025, null);
            table.set(1026, true);
            table.set(1027, false);
        },
    };
    return {
        __proto__: null,
        "./bindings_bg.js": import0,
    };
}

function wasm_bindgen_0000000000000000___convert__closures_____invoke_______true_(arg0, arg1) {
    wasm.wasm_bindgen_0000000000000000___convert__closures_____invoke_______true_(arg0, arg1);
}

function wasm_bindgen_0000000000000000___convert__closures_____invoke___core_6a51abefd5362b2___result__Result_wasm_bindgen_0000000000000000___JsValue__wasm_bindgen_0000000000000000___JsValue___true_(arg0, arg1) {
    const ret = wasm.wasm_bindgen_0000000000000000___convert__closures_____invoke___core_6a51abefd5362b2___result__Result_wasm_bindgen_0000000000000000___JsValue__wasm_bindgen_0000000000000000___JsValue___true_(arg0, arg1);
    if (ret[2]) {
        throw takeFromExternrefTable0(ret[1]);
    }
    return takeFromExternrefTable0(ret[0]);
}

function wasm_bindgen_0000000000000000___convert__closures_____invoke___wasm_bindgen_0000000000000000___JsValue__wasm_bindgen_0000000000000000___JsValue__wasm_bindgen_0000000000000000___JsValue__core_6a51abefd5362b2___result__Result_wasm_bindgen_0000000000000000___JsValue__wasm_bindgen_0000000000000000___JsValue___true_(arg0, arg1, arg2, arg3, arg4) {
    const ret = wasm.wasm_bindgen_0000000000000000___convert__closures_____invoke___wasm_bindgen_0000000000000000___JsValue__wasm_bindgen_0000000000000000___JsValue__wasm_bindgen_0000000000000000___JsValue__core_6a51abefd5362b2___result__Result_wasm_bindgen_0000000000000000___JsValue__wasm_bindgen_0000000000000000___JsValue___true_(arg0, arg1, arg2, arg3, arg4);
    if (ret[2]) {
        throw takeFromExternrefTable0(ret[1]);
    }
    return takeFromExternrefTable0(ret[0]);
}

function wasm_bindgen_0000000000000000___convert__closures_____invoke___u32______true_(arg0, arg1, arg2) {
    wasm.wasm_bindgen_0000000000000000___convert__closures_____invoke___u32______true_(arg0, arg1, arg2);
}

function addToExternrefTable0(obj) {
    const idx = wasm.__externref_table_alloc();
    wasm.__wbindgen_externrefs.set(idx, obj);
    return idx;
}

const CLOSURE_DTORS = (typeof FinalizationRegistry === 'undefined')
    ? { register: () => {}, unregister: () => {} }
    : new FinalizationRegistry(state => wasm.__wbindgen_destroy_closure(state.a, state.b));

function getCachedStringFromWasm0(ptr, len) {
    if (ptr === 0) {
        return getFromExternrefTable0(len);
    } else {
        return getStringFromWasm0(ptr, len);
    }
}

let cachedDataViewMemory0 = null;
function getDataViewMemory0() {
    if (cachedDataViewMemory0 === null || cachedDataViewMemory0.buffer.detached === true || (cachedDataViewMemory0.buffer.detached === undefined && cachedDataViewMemory0.buffer !== wasm.memory.buffer)) {
        cachedDataViewMemory0 = new DataView(wasm.memory.buffer);
    }
    return cachedDataViewMemory0;
}

function getFromExternrefTable0(idx) { return wasm.__wbindgen_externrefs.get(idx); }

function getStringFromWasm0(ptr, len) {
    ptr = ptr >>> 0;
    return decodeText(getUint8ArrayMemory0().subarray(ptr, ptr + len));
}

let cachedUint8ArrayMemory0 = null;
function getUint8ArrayMemory0() {
    if (cachedUint8ArrayMemory0 === null || cachedUint8ArrayMemory0.byteLength === 0) {
        cachedUint8ArrayMemory0 = new Uint8Array(wasm.memory.buffer);
    }
    return cachedUint8ArrayMemory0;
}

function handleError(f, args) {
    try {
        return f.apply(this, args);
    } catch (e) {
        const idx = addToExternrefTable0(e);
        wasm.__wbindgen_exn_store(idx);
    }
}

function isLikeNone(x) {
    return x === undefined || x === null;
}

function makeClosure(arg0, arg1, f) {
    const state = { a: arg0, b: arg1, cnt: 1 };
    const real = (...args) => {

        // First up with a closure we increment the internal reference
        // count. This ensures that the Rust closure environment won't
        // be deallocated while we're invoking it.
        state.cnt++;
        try {
            return f(state.a, state.b, ...args);
        } finally {
            real._wbg_cb_unref();
        }
    };
    real._wbg_cb_unref = () => {
        if (--state.cnt === 0) {
            wasm.__wbindgen_destroy_closure(state.a, state.b);
            state.a = 0;
            CLOSURE_DTORS.unregister(state);
        }
    };
    CLOSURE_DTORS.register(real, state, state);
    return real;
}

function makeMutClosure(arg0, arg1, f) {
    const state = { a: arg0, b: arg1, cnt: 1 };
    const real = (...args) => {

        // First up with a closure we increment the internal reference
        // count. This ensures that the Rust closure environment won't
        // be deallocated while we're invoking it.
        state.cnt++;
        const a = state.a;
        state.a = 0;
        try {
            return f(a, state.b, ...args);
        } finally {
            state.a = a;
            real._wbg_cb_unref();
        }
    };
    real._wbg_cb_unref = () => {
        if (--state.cnt === 0) {
            wasm.__wbindgen_destroy_closure(state.a, state.b);
            state.a = 0;
            CLOSURE_DTORS.unregister(state);
        }
    };
    CLOSURE_DTORS.register(real, state, state);
    return real;
}

function passStringToWasm0(arg, malloc, realloc) {
    if (realloc === undefined) {
        const buf = cachedTextEncoder.encode(arg);
        const ptr = malloc(buf.length, 1) >>> 0;
        getUint8ArrayMemory0().subarray(ptr, ptr + buf.length).set(buf);
        WASM_VECTOR_LEN = buf.length;
        return ptr;
    }

    let len = arg.length;
    let ptr = malloc(len, 1) >>> 0;

    const mem = getUint8ArrayMemory0();

    let offset = 0;

    for (; offset < len; offset++) {
        const code = arg.charCodeAt(offset);
        if (code > 0x7F) break;
        mem[ptr + offset] = code;
    }
    if (offset !== len) {
        if (offset !== 0) {
            arg = arg.slice(offset);
        }
        ptr = realloc(ptr, len, len = offset + arg.length * 3, 1) >>> 0;
        const view = getUint8ArrayMemory0().subarray(ptr + offset, ptr + len);
        const ret = cachedTextEncoder.encodeInto(arg, view);

        offset += ret.written;
        ptr = realloc(ptr, len, offset, 1) >>> 0;
    }

    WASM_VECTOR_LEN = offset;
    return ptr;
}

function takeFromExternrefTable0(idx) {
    const value = wasm.__wbindgen_externrefs.get(idx);
    wasm.__externref_table_dealloc(idx);
    return value;
}

let cachedTextDecoder = new TextDecoder('utf-8', { ignoreBOM: true });
cachedTextDecoder.decode();
const MAX_SAFARI_DECODE_BYTES = 2146435072;
let numBytesDecoded = 0;
function decodeText(bytes) {
    numBytesDecoded += bytes.length;
    if (numBytesDecoded >= MAX_SAFARI_DECODE_BYTES) {
        cachedTextDecoder = new TextDecoder('utf-8', { ignoreBOM: true });
        cachedTextDecoder.decode();
        numBytesDecoded = bytes.length;
    }
    return cachedTextDecoder.decode(bytes);
}

const cachedTextEncoder = new TextEncoder();

if (!('encodeInto' in cachedTextEncoder)) {
    cachedTextEncoder.encodeInto = function (arg, view) {
        const buf = cachedTextEncoder.encode(arg);
        view.set(buf);
        return {
            read: arg.length,
            written: buf.length
        };
    };
}

let WASM_VECTOR_LEN = 0;

let wasmModule, wasmInstance, wasm;
function __wbg_finalize_init(instance, module) {
    wasmInstance = instance;
    wasm = instance.exports;
    wasmModule = module;
    cachedDataViewMemory0 = null;
    cachedUint8ArrayMemory0 = null;
    wasm.__wbindgen_start();
    return wasm;
}

async function __wbg_load(module, imports) {
    if (typeof Response === 'function' && module instanceof Response) {
        if (!module.ok) {
            throw new Error(`failed to fetch Wasm: ${module.status} ${module.statusText} fetching '${module.url}'`);
        }

        if (typeof WebAssembly.instantiateStreaming === 'function') {
            try {
                return await WebAssembly.instantiateStreaming(module, imports);
            } catch (e) {
                const validResponse = expectedResponseType(module.type);

                if (validResponse && module.headers.get('Content-Type') !== 'application/wasm') {
                    console.warn("`WebAssembly.instantiateStreaming` failed because your server does not serve Wasm with `application/wasm` MIME type. Falling back to `WebAssembly.instantiate` which is slower. Original error:\n", e);

                } else { throw e; }
            }
        }

        const bytes = await module.arrayBuffer();
        return await WebAssembly.instantiate(bytes, imports);
    } else {
        const instance = await WebAssembly.instantiate(module, imports);

        if (instance instanceof WebAssembly.Instance) {
            return { instance, module };
        } else {
            return instance;
        }
    }

    function expectedResponseType(type) {
        switch (type) {
            case 'basic': case 'cors': case 'default': return true;
        }
        return false;
    }
}

function initSync(module) {
    if (wasm !== undefined) return wasm;


    if (module !== undefined) {
        if (Object.getPrototypeOf(module) === Object.prototype) {
            ({module} = module)
        } else {
            console.warn('using deprecated parameters for `initSync()`; pass a single object instead')
        }
    }

    const imports = __wbg_get_imports();
    if (!(module instanceof WebAssembly.Module)) {
        module = new WebAssembly.Module(module);
    }
    const instance = new WebAssembly.Instance(module, imports);
    return __wbg_finalize_init(instance, module);
}

let __wbg_init_promise;
async function __wbg_init(module_or_path) {
    if (wasm !== undefined) return wasm;
    if (__wbg_init_promise === undefined) {
        __wbg_init_promise = __wbg_init_once(module_or_path);
        __wbg_init_promise.catch(() => { __wbg_init_promise = undefined; });
    }
    return __wbg_init_promise;
}

async function __wbg_init_once(module_or_path) {

    if (module_or_path !== undefined) {
        if (Object.getPrototypeOf(module_or_path) === Object.prototype) {
            ({module_or_path} = module_or_path)
        } else {
            console.warn('using deprecated parameters for the initialization function; pass a single object instead')
        }
    }


    const imports = __wbg_get_imports();

    if (typeof module_or_path === 'string' || (typeof Request === 'function' && module_or_path instanceof Request) || (typeof URL === 'function' && module_or_path instanceof URL)) {
        module_or_path = fetch(module_or_path);
    }

    const { instance, module } = await __wbg_load(await module_or_path, imports);

    return __wbg_finalize_init(instance, module);
}

export { initSync, __wbg_init as default };
