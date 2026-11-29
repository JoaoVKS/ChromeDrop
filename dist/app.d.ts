/* tslint:disable */
/* eslint-disable */

/**
 * Sound analysis for this frame: level, bass, treble, four mid bands (0..~1 each).
 */
export function bolha_audio(values: Float32Array): void;

/**
 * A beat just hit, this hard (0..1).
 */
export function bolha_beat(strength: number): void;

/**
 * A background picture (RGBA8, `w` × `h`), cropped to the stage's aspect.
 */
export function bolha_bg(rgba: Uint8Array, w: number, h: number): void;

export function bolha_bg_clear(): void;

export function bolha_cam_size(): Uint32Array;

/**
 * The settings panel's values, in the order of `input::Config`.
 */
export function bolha_config(values: Float32Array): void;

export function bolha_config_len(): number;

/**
 * One RGBA frame of `bolha_cam_size()` pixels for the chrome to reflect.
 */
export function bolha_frame(rgba: Uint8Array): void;

/**
 * Stop reflecting a frame (camera turned off and no background picture).
 */
export function bolha_frame_clear(): void;

/**
 * Calls every drop back to the main bubble.
 */
export function bolha_gather(): void;

/**
 * A motion grid (`cols` × `rows`, 0..1 per cell, mirrored so x matches the screen).
 */
export function bolha_motion(grid: Float32Array, cols: number, rows: number): void;

/**
 * Pointer position, 0..1 of the viewport (y down); `inside` false when it left the page.
 */
export function bolha_pointer(x: number, y: number, inside: boolean): void;

/**
 * The main bubble's shape as a signed distance field (`w` × `h`, negative inside, in
 * fractions of the longer side) and its deepest inside point.
 */
export function bolha_shape(sdf: Float32Array, w: number, h: number, depth: number): void;

/**
 * Back to a plain round bubble.
 */
export function bolha_shape_clear(): void;

/**
 * 0 waiting, 1 camera live, 2 no camera.
 */
export function bolha_source(source: number): void;

/**
 * A quick click / tap at this point (0..1 of the viewport): splits the nearest bubble.
 */
export function bolha_tap(x: number, y: number): void;

/**
 * Gravity along the screen plane, in g (y down), from the accelerometer.
 */
export function bolha_tilt(x: number, y: number): void;

/**
 * Show (true) or hide (false) the HUD.
 */
export function bolha_ui(visible: boolean): void;

export function start(): void;

export type InitInput = RequestInfo | URL | Response | BufferSource | WebAssembly.Module;

export interface InitOutput {
    readonly memory: WebAssembly.Memory;
    readonly bolha_audio: (a: number, b: number) => void;
    readonly bolha_beat: (a: number) => void;
    readonly bolha_bg: (a: number, b: number, c: number, d: number) => void;
    readonly bolha_bg_clear: () => void;
    readonly bolha_cam_size: () => [number, number];
    readonly bolha_config: (a: number, b: number) => void;
    readonly bolha_config_len: () => number;
    readonly bolha_frame: (a: number, b: number) => void;
    readonly bolha_frame_clear: () => void;
    readonly bolha_gather: () => void;
    readonly bolha_motion: (a: number, b: number, c: number, d: number) => void;
    readonly bolha_pointer: (a: number, b: number, c: number) => void;
    readonly bolha_shape: (a: number, b: number, c: number, d: number, e: number) => void;
    readonly bolha_shape_clear: () => void;
    readonly bolha_source: (a: number) => void;
    readonly bolha_tap: (a: number, b: number) => void;
    readonly bolha_tilt: (a: number, b: number) => void;
    readonly bolha_ui: (a: number) => void;
    readonly start: () => void;
    readonly wasm_bindgen_836ef9d8f7fab0aa___convert__closures_____invoke___alloc_42d2b33bd937efdb___string__String__f32__f32__f32__alloc_42d2b33bd937efdb___vec__Vec_u32___true_: (a: number, b: number, c: number, d: number, e: number, f: number, g: number) => [number, number];
    readonly wasm_bindgen_836ef9d8f7fab0aa___convert__closures_____invoke___alloc_42d2b33bd937efdb___string__String__alloc_42d2b33bd937efdb___string__String______true_: (a: number, b: number, c: number, d: number, e: number, f: number) => void;
    readonly wasm_bindgen_836ef9d8f7fab0aa___convert__closures_____invoke___alloc_42d2b33bd937efdb___string__String__bool__true_: (a: number, b: number, c: number, d: number) => number;
    readonly wasm_bindgen_836ef9d8f7fab0aa___convert__closures_____invoke___alloc_42d2b33bd937efdb___string__String______true_: (a: number, b: number, c: number, d: number) => void;
    readonly wasm_bindgen_836ef9d8f7fab0aa___convert__closures_____invoke___js_sys_c121e698cdad811b___Array__web_sys_87d5b05f1dac0575___features__gen_ResizeObserver__ResizeObserver______true_: (a: number, b: number, c: any, d: any) => void;
    readonly wasm_bindgen_836ef9d8f7fab0aa___convert__closures_____invoke___js_sys_c121e698cdad811b___Function_fn_wasm_bindgen_836ef9d8f7fab0aa___JsValue_____wasm_bindgen_836ef9d8f7fab0aa___sys__Undefined___js_sys_c121e698cdad811b___Function_fn_wasm_bindgen_836ef9d8f7fab0aa___JsValue_____wasm_bindgen_836ef9d8f7fab0aa___sys__Undefined_______true_: (a: number, b: number, c: any, d: any) => void;
    readonly wasm_bindgen_836ef9d8f7fab0aa___convert__closures_____invoke___wasm_bindgen_836ef9d8f7fab0aa___JsValue__core_37ee0ce0c4cd57d5___result__Result_____wasm_bindgen_836ef9d8f7fab0aa___JsError___true_: (a: number, b: number, c: any) => [number, number];
    readonly wasm_bindgen_836ef9d8f7fab0aa___convert__closures_____invoke___wasm_bindgen_836ef9d8f7fab0aa___sys__JsNullable_wgpu_311ac71eebc4a564___backend__webgpu__webgpu_sys__gen_GpuError__GpuError___core_37ee0ce0c4cd57d5___result__Result_____wasm_bindgen_836ef9d8f7fab0aa___JsError___true_: (a: number, b: number, c: any) => [number, number];
    readonly wasm_bindgen_836ef9d8f7fab0aa___convert__closures_____invoke___wasm_bindgen_836ef9d8f7fab0aa___sys__JsNullable_wgpu_311ac71eebc4a564___backend__webgpu__webgpu_sys__gen_GpuError__GpuError___core_37ee0ce0c4cd57d5___result__Result_____wasm_bindgen_836ef9d8f7fab0aa___JsError___true__34: (a: number, b: number, c: any) => [number, number];
    readonly wasm_bindgen_836ef9d8f7fab0aa___convert__closures_____invoke___wasm_bindgen_836ef9d8f7fab0aa___sys__JsNullable_wgpu_311ac71eebc4a564___backend__webgpu__webgpu_sys__gen_GpuError__GpuError___core_37ee0ce0c4cd57d5___result__Result_____wasm_bindgen_836ef9d8f7fab0aa___JsError___true__35: (a: number, b: number, c: any) => [number, number];
    readonly wasm_bindgen_836ef9d8f7fab0aa___convert__closures_____invoke___bool__wasm_bindgen_836ef9d8f7fab0aa___JsValue__true_: (a: number, b: number, c: number) => any;
    readonly wasm_bindgen_836ef9d8f7fab0aa___convert__closures_____invoke___core_37ee0ce0c4cd57d5___option__Option_web_sys_87d5b05f1dac0575___features__gen_Blob__Blob_______true_: (a: number, b: number, c: number) => void;
    readonly wasm_bindgen_836ef9d8f7fab0aa___convert__closures_____invoke___wasm_bindgen_836ef9d8f7fab0aa___JsValue______true_: (a: number, b: number, c: any) => void;
    readonly wasm_bindgen_836ef9d8f7fab0aa___convert__closures_____invoke___wasm_bindgen_836ef9d8f7fab0aa___JsValue______true__24: (a: number, b: number, c: any) => void;
    readonly wasm_bindgen_836ef9d8f7fab0aa___convert__closures_____invoke___wasm_bindgen_836ef9d8f7fab0aa___JsValue______true__25: (a: number, b: number, c: any) => void;
    readonly wasm_bindgen_836ef9d8f7fab0aa___convert__closures_____invoke___wasm_bindgen_836ef9d8f7fab0aa___JsValue______true__26: (a: number, b: number, c: any) => void;
    readonly wasm_bindgen_836ef9d8f7fab0aa___convert__closures_____invoke___wasm_bindgen_836ef9d8f7fab0aa___JsValue______true__30: (a: number, b: number, c: any) => void;
    readonly wasm_bindgen_836ef9d8f7fab0aa___convert__closures_____invoke___wasm_bindgen_836ef9d8f7fab0aa___JsValue______true__31: (a: number, b: number, c: any) => void;
    readonly wasm_bindgen_836ef9d8f7fab0aa___convert__closures_____invoke___wasm_bindgen_836ef9d8f7fab0aa___JsValue______true__32: (a: number, b: number, c: any) => void;
    readonly wasm_bindgen_836ef9d8f7fab0aa___convert__closures_____invoke___wasm_bindgen_836ef9d8f7fab0aa___JsValue______true__33: (a: number, b: number, c: any) => void;
    readonly wasm_bindgen_836ef9d8f7fab0aa___convert__closures_____invoke___wgpu_311ac71eebc4a564___backend__webgpu__webgpu_sys__gen_GpuDeviceLostInfo__GpuDeviceLostInfo______true_: (a: number, b: number, c: any) => void;
    readonly wasm_bindgen_836ef9d8f7fab0aa___convert__closures_____invoke___wgpu_311ac71eebc4a564___backend__webgpu__webgpu_sys__gen_GpuDeviceLostInfo__GpuDeviceLostInfo______true__29: (a: number, b: number, c: any) => void;
    readonly wasm_bindgen_836ef9d8f7fab0aa___convert__closures_____invoke_______true_: (a: number, b: number) => void;
    readonly wasm_bindgen_836ef9d8f7fab0aa___convert__closures_____invoke_______true__1_: (a: number, b: number) => void;
    readonly __wbindgen_malloc: (a: number, b: number) => number;
    readonly __wbindgen_realloc: (a: number, b: number, c: number, d: number) => number;
    readonly __externref_table_alloc: () => number;
    readonly __wbindgen_externrefs: WebAssembly.Table;
    readonly __wbindgen_exn_store: (a: number) => void;
    readonly __wbindgen_free: (a: number, b: number, c: number) => void;
    readonly __wbindgen_destroy_closure: (a: number, b: number) => void;
    readonly __externref_table_dealloc: (a: number) => void;
    readonly __wbindgen_start: () => void;
}

export type SyncInitInput = BufferSource | WebAssembly.Module;

/**
 * Instantiates the given `module`, which can either be bytes or
 * a precompiled `WebAssembly.Module`.
 *
 * @param {{ module: SyncInitInput }} module - Passing `SyncInitInput` directly is deprecated.
 *
 * @returns {InitOutput}
 */
export function initSync(module: { module: SyncInitInput } | SyncInitInput): InitOutput;

/**
 * If `module_or_path` is {RequestInfo} or {URL}, makes a request and
 * for everything else, calls `WebAssembly.instantiate` directly.
 *
 * @param {{ module_or_path: InitInput | Promise<InitInput> }} module_or_path - Passing `InitInput` directly is deprecated.
 *
 * @returns {Promise<InitOutput>}
 */
export default function __wbg_init (module_or_path?: { module_or_path: InitInput | Promise<InitInput> } | InitInput | Promise<InitInput>): Promise<InitOutput>;
