//! Compares `shim/kernels.cpp` and `shim/attention.cpp` with ggml's own code,
//! bit for bit, on sums made up here. It needs no model. It fails when a new
//! llama.cpp or a new compiler adds the numbers up in another way, or no
//! longer comes past our code. `tools/build-release.sh` runs it.
#![cfg(kernels)]

use std::ffi::{c_char, c_int, c_void, CStr};
use std::ptr::null_mut;

type Tensor = *mut c_void;

#[repr(C)]
struct Memory {
    size: usize,
    at: *mut c_void,
    no_alloc: bool,
}

const F32: c_int = 0;
const F16: c_int = 1;
const Q4_0: c_int = 2;

extern "C" {
    fn mk_use_kernel(name: *const c_char) -> bool;
    fn mk_check_kernel() -> bool;
    fn mk_kernel() -> *const c_char;

    fn ggml_cpu_init();
    fn ggml_init(memory: Memory) -> *mut c_void;
    fn ggml_free(ctx: *mut c_void);
    fn ggml_new_tensor_3d(ctx: *mut c_void, kind: c_int, a: i64, b: i64, c: i64) -> Tensor;
    fn ggml_get_data(tensor: Tensor) -> *mut c_void;
    fn ggml_quantize_chunk(kind: c_int, from: *const f32, to: *mut c_void, start: i64, rows: i64, width: i64, weights: *const f32) -> usize;
    fn ggml_fp32_to_fp16_row(from: *const f32, to: *mut c_void, n: i64);
    fn ggml_mul_mat(ctx: *mut c_void, a: Tensor, b: Tensor) -> Tensor;
    fn ggml_flash_attn_ext(ctx: *mut c_void, q: Tensor, k: Tensor, v: Tensor, mask: Tensor, scale: f32, max_bias: f32, softcap: f32) -> Tensor;
    fn ggml_new_graph(ctx: *mut c_void) -> *mut c_void;
    fn ggml_build_forward_expand(graph: *mut c_void, tensor: Tensor);
    fn ggml_graph_compute_with_ctx(ctx: *mut c_void, graph: *mut c_void, threads: c_int) -> c_int;
}

/// Numbers that look random and are the same on every run.
struct Random(u64);

impl Random {
    /// From -1 to 1.
    fn next(&mut self) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 40) as f32 / (1u32 << 23) as f32 - 1.0
    }

    /// Rows of numbers. Some rows are far larger than others.
    fn rows(&mut self, rows: usize, width: usize, size: f32) -> Vec<f32> {
        (0..rows)
            .flat_map(|_| {
                let size = size * 4f32.powf(self.next());
                (0..width).map(|_| size * self.next()).collect::<Vec<_>>()
            })
            .collect()
    }
}

/// Runs one operation with a kernel, or with ggml's own code, and gives the
/// bits of the result.
fn run(kernel: &CStr, threads: c_int, size: usize, make: impl Fn(*mut c_void) -> Tensor) -> Vec<u32> {
    unsafe {
        mk_use_kernel(kernel.as_ptr());
        let ctx = ggml_init(Memory {
            size: 64 << 20,
            at: null_mut(),
            no_alloc: false,
        });
        let result = make(ctx);
        let graph = ggml_new_graph(ctx);
        ggml_build_forward_expand(graph, result);
        assert_eq!(ggml_graph_compute_with_ctx(ctx, graph, threads), 0);
        let bits = std::slice::from_raw_parts(ggml_get_data(result).cast::<u32>(), size).to_vec();
        ggml_free(ctx);
        bits
    }
}

unsafe fn tensor(ctx: *mut c_void, kind: c_int, [a, b, c]: [usize; 3], from: &[f32]) -> Tensor {
    assert_eq!(from.len(), a * b * c);
    let made = ggml_new_tensor_3d(ctx, kind, a as i64, b as i64, c as i64);
    let to = ggml_get_data(made);
    match kind {
        F32 => std::ptr::copy_nonoverlapping(from.as_ptr(), to.cast(), from.len()),
        F16 => ggml_fp32_to_fp16_row(from.as_ptr(), to, from.len() as i64),
        _ => _ = ggml_quantize_chunk(kind, from.as_ptr(), to, 0, (b * c) as i64, a as i64, std::ptr::null()),
    }
    made
}

/// One test, because the kernel in use is the same for the whole process.
#[test]
fn every_kernel_gives_the_bits_of_ggml() {
    unsafe { ggml_cpu_init() };
    let names: &[&CStr] = if cfg!(target_arch = "x86_64") {
        &[c"avx512vnni", c"avxvnni", c"avx2"]
    } else {
        &[c"dotprod", c"neon"]
    };
    let (here, not_here): (Vec<&CStr>, Vec<&CStr>) = names.iter().copied().partition(|name| unsafe { mk_use_kernel(name.as_ptr()) });
    assert!(!here.is_empty(), "this processor runs none of the kernels");
    println!("compared with ggml: {here:?}, not checked because this processor cannot run them: {not_here:?}");
    let mut random = Random(0x9E37_79B9_7F4A_7C15);

    // 7 rows are too few for a kernel, and 4,224 numbers in a row too many.
    for (rows, width) in [(576, 576), (1536, 576), (576, 1536), (192, 576), (8, 64), (12, 64), (7, 64), (8, 4224)] {
        let weights = random.rows(rows, width, 0.3);
        for tokens in [1, 2, 3, 4, 5, 7, 16, 65] {
            let input = random.rows(tokens, width, 5.0);
            let make = |ctx| unsafe { ggml_mul_mat(ctx, tensor(ctx, Q4_0, [width, rows, 1], &weights), tensor(ctx, F32, [width, tokens, 1], &input)) };
            let want = run(c"off", 1, rows * tokens, make);
            for (name, threads) in here.iter().flat_map(|name| [(name, 1), (name, 3)]) {
                assert!(
                    run(name, threads, rows * tokens, make) == want,
                    "{name:?}: {rows} rows of {width}, {tokens} tokens, {threads} threads"
                );
            }
        }
    }

    let (heads, kept_heads, width) = (9, 3, 64);
    for kept in [1, 8, 31, 32, 33, 130, 577, 1751] {
        let keys = random.rows(kept * kept_heads, width, 2.0);
        let values = random.rows(kept * kept_heads, width, 1.0);
        // 64 tokens and more are ggml's. The scores of the largest are so far
        // apart that some weights come out as nothing.
        for (tokens, size) in [(1, 1.0), (2, 1.0), (5, 10.0), (17, 1.0), (63, 1.0), (64, 1.0)] {
            let queries = random.rows(tokens * heads, width, size);
            // Each token sees one cell more than the one before it. Now and
            // then a cell is hidden, or marked down.
            let mask: Vec<f32> = (0..tokens * kept)
                .map(|at| match (at % kept + tokens > kept + at / kept, random.next()) {
                    (true, _) if at % kept > 0 => f32::NEG_INFINITY,
                    (_, x) if x > 0.99 => f32::NEG_INFINITY,
                    (_, x) if x < -0.99 => -1.5,
                    _ => 0.0,
                })
                .collect();
            for masked in [false, true] {
                let make = |ctx| unsafe {
                    let mask = if masked { tensor(ctx, F16, [kept, tokens, 1], &mask) } else { null_mut() };
                    let [k, v] = [&keys, &values].map(|from| tensor(ctx, F16, [width, kept, kept_heads], from));
                    ggml_flash_attn_ext(ctx, tensor(ctx, F32, [width, tokens, heads], &queries), k, v, mask, 0.125, 0.0, 0.0)
                };
                let want = run(c"off", 1, width * heads * tokens, make);
                assert_eq!(unsafe { CStr::from_ptr(mk_kernel()) }, c"ggml");
                for (name, threads) in here.iter().flat_map(|name| [(name, 1), (name, 3)]) {
                    assert!(
                        run(name, threads, want.len(), make) == want,
                        "{name:?}: attention, {tokens} tokens over {kept}, {threads} threads, masked {masked}"
                    );
                }
            }
        }
    }

    // Both ways in were used, so llama.cpp still comes past our code.
    let (square, queries) = (random.rows(width, width, 1.0), random.rows(heads, width, 1.0));
    for name in here {
        assert!(unsafe { mk_use_kernel(name.as_ptr()) && mk_check_kernel() }, "{name:?}: the check at the start fails");
        run(name, 1, 1, |ctx| unsafe {
            let q = ggml_mul_mat(ctx, tensor(ctx, Q4_0, [width, width, 1], &square), tensor(ctx, F32, [width, 1, heads], &queries));
            let [k, v] = [(); 2].map(|()| tensor(ctx, F16, [width, 1, heads], &queries));
            ggml_flash_attn_ext(ctx, q, k, v, null_mut(), 0.125, 0.0, 0.0)
        });
        assert_eq!(unsafe { CStr::from_ptr(mk_kernel()) }, name);
    }
}
