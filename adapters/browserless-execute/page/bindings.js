// Generated from `src` by `page-objects`. Do not edit.
/* oxlint-disable */
import { insideRoot, mountedAsset, readArtifact, servedContentType, assetPrefix, remoteResources, state } from '../host/artifacts.mjs';
import { endRun } from '../host/memory.mts';
import { documentParsingMode } from '../host/node-type.mts';
import { baseUrl, root, servedMode } from '../host/options.mts';
import { network } from '../network/ledger.mts';
import { publicFile } from '../network/public-files.mts';
import { observingReplay } from '../network/replay-requests.mts';
import { fetchServed, servedFile, servedOrigin } from '../network/served-origin.mts';
import { corsDecision, imageResponseDecision, mimeEssence, remoteBodyBytes, remoteStylesheetDecision } from '../remote-rules.mjs';
import { rules } from '../worker-rules.mts';
import { default as _default } from 'data-urls';
import { existsSync, realpathSync, statSync } from 'node:fs';
import { basename, join, sep } from 'node:path';
import { MIMEType } from 'whatwg-mimetype';


/**
 * What a picture gets, for an element of the kind that the record names.
 * @param {object} element
 * @param {any} kind
 * @param {string} url
 * @returns {object}
 */
export function answerPicture(element, kind, url) {
    const ret = wasm.answerPicture(element, kind, url);
    if (ret[2]) {
        throw takeFromExternrefTable0(ret[1]);
    }
    return takeFromExternrefTable0(ret[0]);
}

/**
 * The document has its window now.
 * @param {any} window
 */
export function bindWindowForResources(window) {
    wasm.bindWindowForResources(window);
}

/**
 * @param {any} url
 * @returns {boolean}
 */
export function crossOriginUrl(url) {
    const ret = wasm.crossOriginUrl(url);
    if (ret[2]) {
        throw takeFromExternrefTable0(ret[1]);
    }
    return ret[0] !== 0;
}

/**
 * @returns {any}
 */
export function documentBaseUrl() {
    const ret = wasm.documentBaseUrl();
    if (ret[2]) {
        throw takeFromExternrefTable0(ret[1]);
    }
    return takeFromExternrefTable0(ret[0]);
}

/**
 * @returns {any}
 */
export function executedOrigin() {
    const ret = wasm.executedOrigin();
    if (ret[2]) {
        throw takeFromExternrefTable0(ret[1]);
    }
    return takeFromExternrefTable0(ret[0]);
}

/**
 * The file an element of the page fetches: a running server is asked again for it.
 * @param {any} url
 * @param {boolean} exact
 * @param {any} destination
 * @returns {any}
 */
export function fetchLocal(url, exact, destination) {
    const ret = wasm.fetchLocal(url, exact, destination);
    if (ret[2]) {
        throw takeFromExternrefTable0(ret[1]);
    }
    return takeFromExternrefTable0(ret[0]);
}

/**
 * @param {any} input
 * @param {any} init
 * @param {string} url
 * @returns {Promise<any>}
 */
export function fetchRequestFacts(input, init, url) {
    const ret = wasm.fetchRequestFacts(input, init, url);
    return ret;
}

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
 * Installs `fetch` on the window of the document, before the first call of any interface.
 * @param {any} host
 */
export function installFetch(host) {
    const ret = wasm.installFetch(host);
    if (ret[1]) {
        throw takeFromExternrefTable0(ret[0]);
    }
}

export function installXhr() {
    const ret = wasm.installXhr();
    if (ret[1]) {
        throw takeFromExternrefTable0(ret[0]);
    }
}

/**
 * @param {any} node
 * @param {any} sheet
 * @returns {object}
 */
export function linkedSheetText(node, sheet) {
    const ret = wasm.linkedSheetText(node, sheet);
    if (ret[2]) {
        throw takeFromExternrefTable0(ret[1]);
    }
    return takeFromExternrefTable0(ret[0]);
}

/**
 * @param {string} url
 * @param {any} facts
 * @returns {any}
 */
export function localRequestFile(url, facts) {
    const ret = wasm.localRequestFile(url, facts);
    if (ret[2]) {
        throw takeFromExternrefTable0(ret[1]);
    }
    return takeFromExternrefTable0(ret[0]);
}

/**
 * @param {any} kind
 * @param {string} url
 * @param {any} facts
 * @param {any} reason
 * @returns {object}
 */
export function pendingRemoteRequest(kind, url, facts, reason) {
    const ret = wasm.pendingRemoteRequest(kind, url, facts, reason);
    if (ret[2]) {
        throw takeFromExternrefTable0(ret[1]);
    }
    return takeFromExternrefTable0(ret[0]);
}

/**
 * @param {object} element
 */
export function releasePicture(element) {
    wasm.releasePicture(element);
}

/**
 * @param {any} url
 * @returns {any}
 */
export function remoteResourceEntry(url) {
    const ret = wasm.remoteResourceEntry(url);
    if (ret[2]) {
        throw takeFromExternrefTable0(ret[1]);
    }
    return takeFromExternrefTable0(ret[0]);
}

/**
 * @param {any} kind
 * @param {string} url
 * @returns {boolean}
 */
export function requestFails(kind, url) {
    const ret = wasm.requestFails(kind, url);
    if (ret[2]) {
        throw takeFromExternrefTable0(ret[1]);
    }
    return ret[0] !== 0;
}

/**
 * The file at an address, or null. `ask` stands in for the running server.
 * @param {any} url
 * @param {boolean | null | undefined} exact
 * @param {any} destination
 * @param {Function | null} [ask]
 * @returns {any}
 */
export function resolveLocal(url, exact, destination, ask) {
    const ret = wasm.resolveLocal(url, isLikeNone(exact) ? 0xFFFFFF : exact ? 1 : 0, destination, isLikeNone(ask) ? 0 : addToExternrefTable0(ask));
    if (ret[2]) {
        throw takeFromExternrefTable0(ret[1]);
    }
    return takeFromExternrefTable0(ret[0]);
}

/**
 * Undefined without exactly one answer of the state.
 * @param {any} url
 * @returns {any}
 */
export function resourceEntry(url) {
    const ret = wasm.resourceEntry(url);
    if (ret[2]) {
        throw takeFromExternrefTable0(ret[1]);
    }
    return takeFromExternrefTable0(ret[0]);
}

/**
 * What `file` answers at the address `url`.
 * @param {any} file
 * @param {string} url
 * @returns {any}
 */
export function responseFor(file, url) {
    const ret = wasm.responseFor(file, url);
    if (ret[2]) {
        throw takeFromExternrefTable0(ret[1]);
    }
    return takeFromExternrefTable0(ret[0]);
}

/**
 * @param {any} original
 * @param {boolean} written
 * @param {boolean} disabled
 * @param {any} first
 * @param {any} now
 * @returns {boolean}
 */
export function sheetHasChanged(original, written, disabled, first, now) {
    const ret = wasm.sheetHasChanged(original, written, disabled, first, now);
    if (ret[2]) {
        throw takeFromExternrefTable0(ret[1]);
    }
    return ret[0] !== 0;
}

/**
 * The document asks for its first files before anything is installed.
 */
export function start() {
    wasm.start();
}

/**
 * The document fetches a style sheet only for a `link`, or for the imports of a `style`.
 * @param {any} element
 * @returns {boolean}
 */
export function stylesheetFetchOwner(element) {
    const ret = wasm.stylesheetFetchOwner(element);
    if (ret[2]) {
        throw takeFromExternrefTable0(ret[1]);
    }
    return ret[0] !== 0;
}

/**
 * @param {any} file
 * @param {string} href
 * @param {any} document
 * @returns {object}
 */
export function stylesheetResponseDecision(file, href, document) {
    const ret = wasm.stylesheetResponseDecision(file, href, document);
    if (ret[2]) {
        throw takeFromExternrefTable0(ret[1]);
    }
    return takeFromExternrefTable0(ret[0]);
}

/**
 * @param {any} entry
 * @param {any} signal
 * @returns {Promise<any>}
 */
export function waitForAnswer(entry, signal) {
    const ret = wasm.waitForAnswer(entry, signal);
    if (ret[2]) {
        throw takeFromExternrefTable0(ret[1]);
    }
    return takeFromExternrefTable0(ret[0]);
}
function __wbg_get_imports() {
    const import0 = {
        __proto__: null,
        __wbg_String_84bf419d4a7f1a16: function() { return handleError(function (arg0) {
            const ret = String(arg0);
            return ret;
        }, arguments); },
        __wbg___wbindgen_boolean_get_4f1baf9a00be3c74: function(arg0) {
            const v = arg0;
            const ret = typeof(v) === 'boolean' ? v : undefined;
            return isLikeNone(ret) ? 0xFFFFFF : ret ? 1 : 0;
        },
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
        __wbg___wbindgen_jsval_eq_38d7bfbe4cc84039: function(arg0, arg1) {
            const ret = arg0 === arg1;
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
        __wbg_append_80b11d3124ad0c37: function() { return handleError(function (arg0, arg1, arg2) {
            arg0.append(arg1, arg2);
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
        __wbg_basename_0521c135ec699771: function(arg0, arg1) {
            const ret = basename(arg1);
            const ptr1 = passStringToWasm0(ret, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
            const len1 = WASM_VECTOR_LEN;
            getDataViewMemory0().setInt32((arg0 >>> 0) + 4 * 1, len1, true);
            getDataViewMemory0().setInt32((arg0 >>> 0) + 4 * 0, ptr1, true);
        },
        __wbg_bind_ca3bc04a43aad2cb: function(arg0, arg1, arg2) {
            const ret = arg0.bind(arg1, arg2);
            return ret;
        },
        __wbg_call_40b008ba32f73991: function() { return handleError(function (arg0, arg1) {
            const ret = arg0.call(arg1);
            return ret;
        }, arguments); },
        __wbg_call_a410eb4b59ed5965: function() { return handleError(function (arg0, arg1, arg2) {
            const ret = arg0.call(arg1, arg2);
            return ret;
        }, arguments); },
        __wbg_call_fc92fee6137d452d: function() { return handleError(function (arg0, arg1, arg2, arg3) {
            const ret = arg0.call(arg1, arg2, arg3);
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
        __wbg_corsDecision_d8179f1301a5ab68: function() { return handleError(function (arg0, arg1, arg2) {
            const ret = corsDecision(arg0, arg1, arg2);
            return ret;
        }, arguments); },
        __wbg_create_8853e9d4d0f625e5: function(arg0) {
            const ret = Object.create(arg0);
            return ret;
        },
        __wbg_decodeURIComponent_ccd4273738eaf684: function() { return handleError(function (arg0, arg1) {
            var v0 = getCachedStringFromWasm0(arg0, arg1);
            const ret = decodeURIComponent(v0);
            return ret;
        }, arguments); },
        __wbg_decode_a6c51058c35767a1: function() { return handleError(function (arg0, arg1) {
            const ret = arg0.decode(arg1);
            return ret;
        }, arguments); },
        __wbg_default_f08e2f31a6fcd288: function() { return handleError(function (arg0) {
            const ret = _default(arg0);
            return ret;
        }, arguments); },
        __wbg_defineProperty_2a218dbe4af87b65: function() { return handleError(function (arg0, arg1, arg2) {
            const ret = Reflect.defineProperty(arg0, arg1, arg2);
            return ret;
        }, arguments); },
        __wbg_define_5278b15863783699: function() { return handleError(function (arg0, arg1, arg2, arg3) {
            var v0 = getCachedStringFromWasm0(arg1, arg2);
            arg0.define(v0, arg3);
        }, arguments); },
        __wbg_delete_e0bbcae7b4b2b303: function(arg0, arg1) {
            const ret = arg0.delete(arg1);
            return ret;
        },
        __wbg_dispatchEvent_fa64c4d037786168: function() { return handleError(function (arg0, arg1) {
            const ret = arg0.dispatchEvent(arg1);
            return ret;
        }, arguments); },
        __wbg_documentParsingMode_f1848650466d9b50: function() { return handleError(function (arg0) {
            const ret = documentParsingMode(arg0);
            return ret;
        }, arguments); },
        __wbg_done_57e08d0be6e30c02: function(arg0) {
            const ret = arg0.done;
            return ret;
        },
        __wbg_dui_task_defer_abort_24d3f0e3d9d71d3c: function() { return handleError(function () {
            const ret = rules.dui_task_defer_abort();
            return ret;
        }, arguments); },
        __wbg_encode_315c9b8f71498d0f: function(arg0, arg1) {
            const ret = arg0.encode(arg1);
            return ret;
        },
        __wbg_endRun_b072a560fe1351bd: function(arg0, arg1, arg2) {
            var v0 = getCachedStringFromWasm0(arg0, arg1);
            endRun(v0, arg2);
        },
        __wbg_endsWith_738f14a610a87833: function(arg0, arg1, arg2, arg3) {
            var v0 = getCachedStringFromWasm0(arg1, arg2);
            const ret = arg0.endsWith(v0, arg3);
            return ret;
        },
        __wbg_entries_7bb1459bd9b5c2b9: function(arg0) {
            const ret = Object.entries(arg0);
            return ret;
        },
        __wbg_existsSync_3310e988a2805c3b: function() { return handleError(function (arg0) {
            const ret = existsSync(arg0);
            return ret;
        }, arguments); },
        __wbg_fetchServed_271ba9fdb59ffbe2: function() { return handleError(function (arg0, arg1) {
            const ret = fetchServed(arg0, arg1);
            return ret;
        }, arguments); },
        __wbg_from_4ae8e22e743f49e1: function(arg0, arg1, arg2) {
            var v0 = getCachedStringFromWasm0(arg1, arg2);
            const ret = Buffer.from(arg0, v0);
            return ret;
        },
        __wbg_from_eac91875c8a5ffa4: function(arg0) {
            const ret = Array.from(arg0);
            return ret;
        },
        __wbg_getAll_53dcb647d143dc31: function(arg0, arg1, arg2) {
            var v0 = getCachedStringFromWasm0(arg1, arg2);
            const ret = arg0.getAll(v0);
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
        __wbg_get_e2b01450d8dac395: function(arg0, arg1, arg2) {
            var v0 = getCachedStringFromWasm0(arg1, arg2);
            const ret = arg0.get(v0);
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
        __wbg_hasOwn_19cf56c2a374e9e5: function(arg0, arg1) {
            const ret = Object.hasOwn(arg0, arg1);
            return ret;
        },
        __wbg_has_13081231e13ca01a: function(arg0, arg1, arg2) {
            var v0 = getCachedStringFromWasm0(arg1, arg2);
            const ret = arg0.has(v0);
            return ret;
        },
        __wbg_has_2c4d5cf25ec8c1cf: function() { return handleError(function (arg0, arg1) {
            const ret = Reflect.has(arg0, arg1);
            return ret;
        }, arguments); },
        __wbg_has_9da6a6123c539316: function(arg0, arg1) {
            const ret = arg0.has(arg1);
            return ret;
        },
        __wbg_has_d601caa8282ae2ca: function(arg0, arg1, arg2) {
            var v0 = getCachedStringFromWasm0(arg1, arg2);
            const ret = arg0.has(v0);
            return ret;
        },
        __wbg_href_3cbf7797c6d1064c: function(arg0) {
            const ret = arg0.href;
            return ret;
        },
        __wbg_imageResponseDecision_9750f46d4df1b4f0: function() { return handleError(function (arg0, arg1, arg2) {
            const ret = imageResponseDecision(arg0, arg1, arg2);
            return ret;
        }, arguments); },
        __wbg_includes_0a1f1c2c693261b6: function(arg0, arg1, arg2, arg3) {
            var v0 = getCachedStringFromWasm0(arg1, arg2);
            const ret = arg0.includes(v0, arg3);
            return ret;
        },
        __wbg_indexOf_f23b7abee0a86624: function(arg0, arg1, arg2, arg3) {
            var v0 = getCachedStringFromWasm0(arg1, arg2);
            const ret = arg0.indexOf(v0, arg3);
            return ret;
        },
        __wbg_insideRoot_b96a066d6fe1a6c4: function() { return handleError(function (arg0) {
            const ret = insideRoot(arg0);
            return ret;
        }, arguments); },
        __wbg_instanceof_ArrayBuffer_12cdaa4161423e6b: function(arg0) {
            let result;
            try {
                result = arg0 instanceof ArrayBuffer;
            } catch (_) {
                result = false;
            }
            const ret = result;
            return ret;
        },
        __wbg_instanceof_Error_74e3cca0c4a69161: function(arg0) {
            let result;
            try {
                result = arg0 instanceof Error;
            } catch (_) {
                result = false;
            }
            const ret = result;
            return ret;
        },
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
        __wbg_isArray_bcf1376d0d732d08: function(arg0) {
            const ret = Array.isArray(arg0);
            return ret;
        },
        __wbg_isFile_500c6eb8eb900d31: function(arg0) {
            const ret = arg0.isFile();
            return ret;
        },
        __wbg_isHTML_ad071c7e9d229343: function(arg0) {
            const ret = arg0.isHTML();
            return ret;
        },
        __wbg_isView_7c4f5a7c257b3a84: function(arg0) {
            const ret = ArrayBuffer.isView(arg0);
            return ret;
        },
        __wbg_isXML_c00fd88721b74540: function(arg0) {
            const ret = arg0.isXML();
            return ret;
        },
        __wbg_is_2248ff2b575d60c7: function(arg0, arg1) {
            const ret = Object.is(arg0, arg1);
            return ret;
        },
        __wbg_join_0eb3fa0210561997: function(arg0, arg1, arg2) {
            var v0 = getCachedStringFromWasm0(arg1, arg2);
            const ret = arg0.join(v0);
            return ret;
        },
        __wbg_join_a9571ee1e93b4d84: function(arg0, arg1, arg2, arg3, arg4) {
            var v0 = getCachedStringFromWasm0(arg1, arg2);
            var v1 = getCachedStringFromWasm0(arg3, arg4);
            const ret = join(arg0, v0, v1);
            return ret;
        },
        __wbg_keys_1c6e51da3646ca5b: function() { return handleError(function (arg0) {
            const ret = arg0.keys();
            return ret;
        }, arguments); },
        __wbg_lastIndexOf_2633f44d1c0e1e76: function(arg0, arg1, arg2) {
            const ret = arg0.lastIndexOf(arg1, arg2);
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
        __wbg_message_43d8c8f1d543a349: function(arg0) {
            const ret = arg0.message;
            return ret;
        },
        __wbg_mimeEssence_8c6d7e4f3ead426d: function() { return handleError(function (arg0) {
            const ret = mimeEssence(arg0);
            return ret;
        }, arguments); },
        __wbg_mountedAsset_5a91b941dd1502f8: function() { return handleError(function (arg0) {
            const ret = mountedAsset(arg0);
            return ret;
        }, arguments); },
        __wbg_new_02a12cbe3db795af: function() {
            const ret = new WeakMap();
            return ret;
        },
        __wbg_new_1033a78a4b4f3c0c: function() { return handleError(function (arg0) {
            const ret = new Headers(arg0);
            return ret;
        }, arguments); },
        __wbg_new_13de428334042d26: function(arg0) {
            const ret = new Uint8Array(arg0);
            return ret;
        },
        __wbg_new_37eb45aaf5eeb820: function() {
            const ret = new Array();
            return ret;
        },
        __wbg_new_453b3cdedd968448: function() { return handleError(function (arg0) {
            const ret = new URL(arg0);
            return ret;
        }, arguments); },
        __wbg_new_4ce6321e012c05f6: function(arg0) {
            const ret = new FinalizationRegistry(arg0);
            return ret;
        },
        __wbg_new_59dd4bd4d4ec30ee: function() { return handleError(function (arg0) {
            const ret = new Headers(arg0);
            return ret;
        }, arguments); },
        __wbg_new_7da53f115fb66156: function(arg0, arg1, arg2, arg3) {
            var v0 = getCachedStringFromWasm0(arg0, arg1);
            var v1 = getCachedStringFromWasm0(arg2, arg3);
            const ret = new RegExp(v0, v1);
            return ret;
        },
        __wbg_new_851f287e78cd660a: function(arg0, arg1) {
            const ret = new Proxy(arg0, arg1);
            return ret;
        },
        __wbg_new_89a6d1dbc4e938fc: function() {
            const ret = new TextEncoder();
            return ret;
        },
        __wbg_new_a1f5289cb8f44357: function() {
            const ret = new WeakMap();
            return ret;
        },
        __wbg_new_ba40181b3f24ac80: function(arg0, arg1) {
            try {
                var state0 = {a: arg0, b: arg1};
                var cb0 = (arg0, arg1) => {
                    const a = state0.a;
                    state0.a = 0;
                    try {
                        return wasm_bindgen_0000000000000000___convert__closures_____invoke___js_sys_0000000000000001___Function_fn_wasm_bindgen_0000000000000000___JsValue_____wasm_bindgen_0000000000000000___sys__Undefined___js_sys_0000000000000001___Function_fn_wasm_bindgen_0000000000000000___JsValue_____wasm_bindgen_0000000000000000___sys__Undefined_______true_(a, state0.b, arg0, arg1);
                    } finally {
                        state0.a = a;
                    }
                };
                const ret = new Promise(cb0);
                return ret;
            } finally {
                state0.a = 0;
            }
        },
        __wbg_new_bef0016c2cb232f5: function() { return handleError(function (arg0) {
            const ret = new TextDecoder(arg0);
            return ret;
        }, arguments); },
        __wbg_new_cd4348290afae586: function() {
            const ret = new Object();
            return ret;
        },
        __wbg_new_e8a55548af3c600d: function() { return handleError(function (arg0, arg1) {
            const ret = new Response(arg0, arg1);
            return ret;
        }, arguments); },
        __wbg_new_ff232dd7fd784c41: function() {
            const ret = new Headers();
            return ret;
        },
        __wbg_new_with_byte_offset_and_length_3cd32055a417f095: function(arg0, arg1, arg2) {
            const ret = new Uint8Array(arg0, arg1 >>> 0, arg2 >>> 0);
            return ret;
        },
        __wbg_new_with_length_01b143a7e5dd5a3e: function(arg0) {
            const ret = new Uint8Array(arg0 >>> 0);
            return ret;
        },
        __wbg_next_af5ac6a08bb0a717: function() { return handleError(function (arg0) {
            const ret = arg0.next();
            return ret;
        }, arguments); },
        __wbg_of_027eb15371aac932: function(arg0) {
            const ret = Array.of(arg0);
            return ret;
        },
        __wbg_origin_cf28a7810e2ec579: function(arg0) {
            const ret = arg0.origin;
            return ret;
        },
        __wbg_origin_df8de30c8db53574: function(arg0) {
            const ret = arg0.origin;
            return ret;
        },
        __wbg_parameters_6cb14f5d6b313b61: function(arg0) {
            const ret = arg0.parameters;
            return ret;
        },
        __wbg_parse_c3f72b5a24f83c01: function() { return handleError(function (arg0, arg1) {
            var v0 = getCachedStringFromWasm0(arg0, arg1);
            const ret = JSON.parse(v0);
            return ret;
        }, arguments); },
        __wbg_parse_e21fc34402bb2825: function() { return handleError(function (arg0) {
            const ret = MIMEType.parse(arg0);
            return isLikeNone(ret) ? 0 : addToExternrefTable0(ret);
        }, arguments); },
        __wbg_parse_f83778db51cf2477: function() { return handleError(function (arg0) {
            const ret = JSON.parse(arg0);
            return ret;
        }, arguments); },
        __wbg_password_b8a5813c7d813acf: function(arg0) {
            const ret = arg0.password;
            return ret;
        },
        __wbg_pathname_771dbf2806e8ae95: function(arg0) {
            const ret = arg0.pathname;
            return ret;
        },
        __wbg_protocol_713f9af89d5123f3: function(arg0, arg1) {
            const ret = arg1.protocol;
            const ptr1 = passStringToWasm0(ret, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
            const len1 = WASM_VECTOR_LEN;
            getDataViewMemory0().setInt32((arg0 >>> 0) + 4 * 1, len1, true);
            getDataViewMemory0().setInt32((arg0 >>> 0) + 4 * 0, ptr1, true);
        },
        __wbg_protocol_a4b38a31f404b6ca: function(arg0) {
            const ret = arg0.protocol;
            return ret;
        },
        __wbg_publicFile_f395dbb298e39af8: function() { return handleError(function (arg0) {
            const ret = publicFile(arg0);
            return ret;
        }, arguments); },
        __wbg_push_1adfeb928448199f: function() { return handleError(function (arg0) {
            const ret = network.failed.push(arg0);
            return ret;
        }, arguments); },
        __wbg_push_6f175cf0ff8f8d03: function() { return handleError(function (arg0) {
            const ret = network.answered.push(arg0);
            return ret;
        }, arguments); },
        __wbg_push_ba4d3da23047caae: function() { return handleError(function (arg0) {
            const ret = network.pending.push(arg0);
            return ret;
        }, arguments); },
        __wbg_push_c9f4893fc209f768: function(arg0, arg1) {
            const ret = arg0.push(arg1);
            return ret;
        },
        __wbg_queueMicrotask_e190cf45e5c51edf: function(arg0) {
            queueMicrotask(arg0);
        },
        __wbg_readArtifact_3080aeb89f3a0d0a: function() { return handleError(function (arg0, arg1, arg2) {
            var v0 = getCachedStringFromWasm0(arg1, arg2);
            const ret = readArtifact(arg0, v0);
            return ret;
        }, arguments); },
        __wbg_readArtifact_cc270aa04290346e: function() { return handleError(function (arg0) {
            const ret = readArtifact(arg0);
            return ret;
        }, arguments); },
        __wbg_realpathSync_101819a95164b3dc: function() { return handleError(function (arg0) {
            const ret = realpathSync(arg0);
            return ret;
        }, arguments); },
        __wbg_register_edc6ce70d3bceb30: function(arg0, arg1, arg2) {
            arg0.register(arg1, arg2);
        },
        __wbg_reject_334b730b3c00849b: function(arg0) {
            const ret = Promise.reject(arg0);
            return ret;
        },
        __wbg_remoteBodyBytes_311591598715266a: function() { return handleError(function (arg0) {
            const ret = remoteBodyBytes(arg0);
            return isLikeNone(ret) ? 0 : addToExternrefTable0(ret);
        }, arguments); },
        __wbg_remoteStylesheetDecision_2b8b2c416f09bbdc: function() { return handleError(function (arg0, arg1) {
            const ret = remoteStylesheetDecision(arg0, arg1);
            return ret;
        }, arguments); },
        __wbg_replace_f86ae6313e989f97: function(arg0, arg1, arg2, arg3) {
            var v0 = getCachedStringFromWasm0(arg2, arg3);
            const ret = arg0.replace(arg1, v0);
            return ret;
        },
        __wbg_resolve_dbf78ab4942478b0: function(arg0) {
            const ret = Promise.resolve(arg0);
            return ret;
        },
        __wbg_resolve_dc1d779f05ff06af: function() { return handleError(function (arg0, arg1) {
            const ret = new URL(arg0, arg1);
            return ret;
        }, arguments); },
        __wbg_scheduledAnswer_b2f87006ae39d796: function() { return handleError(function (arg0, arg1, arg2, arg3) {
            const ret = arg0.scheduledAnswer(arg1, arg2, arg3);
            return ret;
        }, arguments); },
        __wbg_searchParams_9c1bd5ea77229f94: function(arg0) {
            const ret = arg0.searchParams;
            return ret;
        },
        __wbg_search_8ee1049d049e449d: function(arg0, arg1) {
            const ret = arg0.search(arg1);
            return ret;
        },
        __wbg_search_faf913ffc8505781: function(arg0) {
            const ret = arg0.search;
            return ret;
        },
        __wbg_servedContentType_301e56cce3d72037: function() { return handleError(function (arg0) {
            const ret = servedContentType(arg0);
            return ret;
        }, arguments); },
        __wbg_servedFile_e4fb30275df53082: function() { return handleError(function (arg0, arg1) {
            const ret = servedFile(arg0, arg1);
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
        __wbg_set_b104101c132847bc: function() { return handleError(function (arg0, arg1, arg2) {
            arg0.set(arg1, arg2);
        }, arguments); },
        __wbg_set_c54db956e8b63026: function(arg0, arg1, arg2) {
            const ret = arg0.set(arg1, arg2);
            return ret;
        },
        __wbg_set_ebeb60315d315968: function(arg0, arg1, arg2) {
            arg0.set(arg1, arg2);
        },
        __wbg_set_hash_06b268f94e4be4c5: function(arg0, arg1, arg2) {
            var v0 = getCachedStringFromWasm0(arg1, arg2);
            arg0.hash = v0;
        },
        __wbg_slice_8c7f01d7eb703b4e: function(arg0, arg1, arg2) {
            const ret = arg0.slice(arg1 >>> 0, arg2 >>> 0);
            return ret;
        },
        __wbg_splice_4206073ad7755bb7: function(arg0, arg1, arg2, arg3, arg4) {
            const ret = arg0.splice(arg1 >>> 0, arg2 >>> 0, ...(getArrayJsValueViewFromWasm0(arg3, arg4)));
            return ret;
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
        __wbg_statSync_e4fc1e18d58e6ca4: function() { return handleError(function (arg0) {
            const ret = statSync(arg0);
            return ret;
        }, arguments); },
        __wbg_static_accessor_ANSWERED_e140798a2cf0527d: function() {
            const ret = network.answered;
            return ret;
        },
        __wbg_static_accessor_BASE_8a1568bb8c66cff1: function() {
            const ret = baseUrl;
            return ret;
        },
        __wbg_static_accessor_ERRORS_9d6d3bc124291e3f: function() {
            const ret = Error;
            return ret;
        },
        __wbg_static_accessor_MOUNT_2b04490d324d6e8e: function() {
            const ret = assetPrefix;
            return ret;
        },
        __wbg_static_accessor_OBSERVING_c7953d301d0634c0: function() {
            const ret = observingReplay;
            return ret;
        },
        __wbg_static_accessor_PENDING_5a49041fa1481dd3: function() {
            const ret = network.pending;
            return ret;
        },
        __wbg_static_accessor_RECORDED_d9abb0b5d1c5d847: function() {
            const ret = remoteResources;
            return ret;
        },
        __wbg_static_accessor_ROOT_44a61d92ca005bc7: function() {
            const ret = root;
            return ret;
        },
        __wbg_static_accessor_SEPARATOR_08ac444448465c91: function(arg0) {
            const ret = sep;
            const ptr1 = passStringToWasm0(ret, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
            const len1 = WASM_VECTOR_LEN;
            getDataViewMemory0().setInt32((arg0 >>> 0) + 4 * 1, len1, true);
            getDataViewMemory0().setInt32((arg0 >>> 0) + 4 * 0, ptr1, true);
        },
        __wbg_static_accessor_SERVED_a933e3e4bf77114d: function() {
            const ret = servedMode;
            return ret;
        },
        __wbg_static_accessor_SERVER_d9cdddee6c915e30: function() {
            const ret = servedOrigin;
            return ret;
        },
        __wbg_static_accessor_STATE_8e9db6f2f1335cdf: function() {
            const ret = state;
            return ret;
        },
        __wbg_stringify_87bec1458357938a: function() { return handleError(function (arg0) {
            const ret = JSON.stringify(arg0);
            return ret;
        }, arguments); },
        __wbg_toStringTag_1bdd39ac5d866229: function() {
            const ret = Symbol.toStringTag;
            return ret;
        },
        __wbg_toUpperCase_8d865f6da46a9311: function(arg0) {
            const ret = arg0.toUpperCase();
            return ret;
        },
        __wbg_trim_282aaa1d451c47dc: function(arg0) {
            const ret = arg0.trim();
            return ret;
        },
        __wbg_updateAnswer_251460a8cebce682: function() { return handleError(function (arg0, arg1, arg2, arg3, arg4) {
            const ret = arg0.updateAnswer(arg1, arg2, arg3, arg4 >>> 0);
            return isLikeNone(ret) ? 0 : addToExternrefTable0(ret);
        }, arguments); },
        __wbg_username_be70e699ad768691: function(arg0) {
            const ret = arg0.username;
            return ret;
        },
        __wbg_values_01b79ec198898dfb: function(arg0) {
            const ret = Object.values(arg0);
            return ret;
        },
        __wbg_window_a45c4142cd426ae8: function(arg0) {
            const ret = arg0.window;
            return ret;
        },
        __wbindgen_generic_0000000000000001: function(arg0, arg1) {
            // Cast intrinsic for `Closure(Closure { owned: true, function: Function { arguments: [Externref, Externref, Externref], shim_idx: 11, ret: Result(Externref), inner_ret: Some(Result(Externref)) }, mutable: false }) -> Externref`.
            const ret = makeClosure(arg0, arg1, wasm_bindgen_0000000000000000___convert__closures_____invoke___wasm_bindgen_0000000000000000___JsValue__wasm_bindgen_0000000000000000___JsValue__wasm_bindgen_0000000000000000___JsValue__core_0000000000000002___result__Result_wasm_bindgen_0000000000000000___JsValue__wasm_bindgen_0000000000000000___JsValue___true_);
            return ret;
        },
        __wbindgen_generic_0000000000000002: function(arg0, arg1) {
            // Cast intrinsic for `Closure(Closure { owned: true, function: Function { arguments: [Externref, Externref], shim_idx: 4, ret: Result(Externref), inner_ret: Some(Result(Externref)) }, mutable: false }) -> Externref`.
            const ret = makeClosure(arg0, arg1, wasm_bindgen_0000000000000000___convert__closures_____invoke___wasm_bindgen_0000000000000000___JsValue__wasm_bindgen_0000000000000000___JsValue__core_0000000000000002___result__Result_wasm_bindgen_0000000000000000___JsValue__wasm_bindgen_0000000000000000___JsValue___true_);
            return ret;
        },
        __wbindgen_generic_0000000000000003: function(arg0, arg1) {
            // Cast intrinsic for `Closure(Closure { owned: true, function: Function { arguments: [Externref], shim_idx: 9, ret: Result(Externref), inner_ret: Some(Result(Externref)) }, mutable: true }) -> Externref`.
            const ret = makeMutClosure(arg0, arg1, wasm_bindgen_0000000000000000___convert__closures_____invoke___wasm_bindgen_0000000000000000___JsValue__core_0000000000000002___result__Result_wasm_bindgen_0000000000000000___JsValue__wasm_bindgen_0000000000000000___JsValue___true_);
            return ret;
        },
        __wbindgen_generic_0000000000000004: function(arg0, arg1) {
            // Cast intrinsic for `Closure(Closure { owned: true, function: Function { arguments: [U32], shim_idx: 15, ret: Unit, inner_ret: Some(Unit) }, mutable: false }) -> Externref`.
            const ret = makeClosure(arg0, arg1, wasm_bindgen_0000000000000000___convert__closures_____invoke___u32______true_);
            return ret;
        },
        __wbindgen_generic_0000000000000005: function(arg0, arg1) {
            // Cast intrinsic for `Closure(Closure { owned: true, function: Function { arguments: [], shim_idx: 13, ret: Result(Unit), inner_ret: Some(Result(Unit)) }, mutable: true }) -> Externref`.
            const ret = makeMutClosure(arg0, arg1, wasm_bindgen_0000000000000000___convert__closures_____invoke___core_0000000000000002___result__Result_____wasm_bindgen_0000000000000000___JsValue___true_);
            return ret;
        },
        __wbindgen_generic_0000000000000006: function(arg0) {
            // Cast intrinsic for `F64 -> Externref`.
            const ret = arg0;
            return ret;
        },
        __wbindgen_generic_0000000000000007: function(arg0, arg1) {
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

function wasm_bindgen_0000000000000000___convert__closures_____invoke___core_0000000000000002___result__Result_____wasm_bindgen_0000000000000000___JsValue___true_(arg0, arg1) {
    const ret = wasm.wasm_bindgen_0000000000000000___convert__closures_____invoke___core_0000000000000002___result__Result_____wasm_bindgen_0000000000000000___JsValue___true_(arg0, arg1);
    if (ret[1]) {
        throw takeFromExternrefTable0(ret[0]);
    }
}

function wasm_bindgen_0000000000000000___convert__closures_____invoke___wasm_bindgen_0000000000000000___JsValue__core_0000000000000002___result__Result_wasm_bindgen_0000000000000000___JsValue__wasm_bindgen_0000000000000000___JsValue___true_(arg0, arg1, arg2) {
    const ret = wasm.wasm_bindgen_0000000000000000___convert__closures_____invoke___wasm_bindgen_0000000000000000___JsValue__core_0000000000000002___result__Result_wasm_bindgen_0000000000000000___JsValue__wasm_bindgen_0000000000000000___JsValue___true_(arg0, arg1, arg2);
    if (ret[2]) {
        throw takeFromExternrefTable0(ret[1]);
    }
    return takeFromExternrefTable0(ret[0]);
}

function wasm_bindgen_0000000000000000___convert__closures_____invoke___js_sys_0000000000000001___Function_fn_wasm_bindgen_0000000000000000___JsValue_____wasm_bindgen_0000000000000000___sys__Undefined___js_sys_0000000000000001___Function_fn_wasm_bindgen_0000000000000000___JsValue_____wasm_bindgen_0000000000000000___sys__Undefined_______true_(arg0, arg1, arg2, arg3) {
    wasm.wasm_bindgen_0000000000000000___convert__closures_____invoke___js_sys_0000000000000001___Function_fn_wasm_bindgen_0000000000000000___JsValue_____wasm_bindgen_0000000000000000___sys__Undefined___js_sys_0000000000000001___Function_fn_wasm_bindgen_0000000000000000___JsValue_____wasm_bindgen_0000000000000000___sys__Undefined_______true_(arg0, arg1, arg2, arg3);
}

function wasm_bindgen_0000000000000000___convert__closures_____invoke___wasm_bindgen_0000000000000000___JsValue__wasm_bindgen_0000000000000000___JsValue__core_0000000000000002___result__Result_wasm_bindgen_0000000000000000___JsValue__wasm_bindgen_0000000000000000___JsValue___true_(arg0, arg1, arg2, arg3) {
    const ret = wasm.wasm_bindgen_0000000000000000___convert__closures_____invoke___wasm_bindgen_0000000000000000___JsValue__wasm_bindgen_0000000000000000___JsValue__core_0000000000000002___result__Result_wasm_bindgen_0000000000000000___JsValue__wasm_bindgen_0000000000000000___JsValue___true_(arg0, arg1, arg2, arg3);
    if (ret[2]) {
        throw takeFromExternrefTable0(ret[1]);
    }
    return takeFromExternrefTable0(ret[0]);
}

function wasm_bindgen_0000000000000000___convert__closures_____invoke___wasm_bindgen_0000000000000000___JsValue__wasm_bindgen_0000000000000000___JsValue__wasm_bindgen_0000000000000000___JsValue__core_0000000000000002___result__Result_wasm_bindgen_0000000000000000___JsValue__wasm_bindgen_0000000000000000___JsValue___true_(arg0, arg1, arg2, arg3, arg4) {
    const ret = wasm.wasm_bindgen_0000000000000000___convert__closures_____invoke___wasm_bindgen_0000000000000000___JsValue__wasm_bindgen_0000000000000000___JsValue__wasm_bindgen_0000000000000000___JsValue__core_0000000000000002___result__Result_wasm_bindgen_0000000000000000___JsValue__wasm_bindgen_0000000000000000___JsValue___true_(arg0, arg1, arg2, arg3, arg4);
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

function getArrayJsValueViewFromWasm0(ptr, len) {
    ptr = ptr >>> 0;
    const mem = getDataViewMemory0();
    const result = [];
    for (let i = ptr; i < ptr + 4 * len; i += 4) {
        result.push(wasm.__wbindgen_externrefs.get(mem.getUint32(i, true)));
    }
    return result;
}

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
