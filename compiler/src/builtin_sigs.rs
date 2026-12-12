//! Built-in module return type signatures for NeuroAster type inference.
//! Supports both English (`gfx::*`, `snn::*`, `math::*`) and Bangla aliases.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BuiltinRetType {
    Int,
    Float,
    Bool,
    Void,
}

pub fn lookup_builtin_return_type(callee: &str) -> Option<BuiltinRetType> {
    let normalized = callee.trim();
    match normalized {
        // --- gfx::* (Raylib 2D / 3D / Input) ---
        "gfx::init_window" | "গ্রাফিক্স::উইন্ডো_খোলো"
        | "gfx::close_window" | "গ্রাফিক্স::উইন্ডো_বন্ধ"
        | "gfx::should_close" | "গ্রাফিক্স::বন্ধ_হবে_কি"
        | "gfx::begin_drawing" | "গ্রাফিক্স::আঁকা_শুরু"
        | "gfx::end_drawing" | "গ্রাফিক্স::আঁকা_শেষ"
        | "gfx::clear_bg" | "গ্রাফিক্স::পটভূমি_মুছো"
        | "gfx::draw_rect" | "গ্রাফিক্স::আয়তক্ষেত্র_আঁকো"
        | "gfx::draw_text" | "গ্রাফিক্স::লেখা_আঁকো"
        | "gfx::begin_mode_3d" | "গ্রাফিক্স::ত্রিমাত্রিক_শুরু"
        | "gfx::end_mode_3d" | "গ্রাফিক্স::ত্রিমাত্রিক_শেষ"
        | "gfx::draw_grid" | "গ্রাফিক্স::গ্রিড_আঁকো"
        | "gfx::draw_cube" | "গ্রাফিক্স::ঘনক_আঁকো"
        | "gfx::draw_sphere" | "গ্রাফিক্স::গোলক_আঁকো"
        | "gfx::draw_cylinder" | "গ্রাফিক্স::সিলিন্ডার_আঁকো"
        | "gfx::draw_line_3d" | "গ্রাফিক্স::ত্রিমাত্রিক_রেখা"
        | "gfx::is_key_down" | "গ্রাফিক্স::কী_চাপা"
        | "gfx::get_mouse_x" | "গ্রাফিক্স::মাউস_এক্স"
        | "gfx::get_mouse_y" | "গ্রাফিক্স::মাউস_ওয়াই"
        | "gfx::is_mouse_down" | "গ্রাফিক্স::মাউস_চাপা" => Some(BuiltinRetType::Int),

        // --- snn::* (Spiking Neural Network Engine) ---
        "snn::create_layer" | "snn::step" | "snn::spike_count" | "snn::reset" => Some(BuiltinRetType::Int),
        "snn::membrane_potential" | "snn::firing_rate" | "snn::synaptic_current" => Some(BuiltinRetType::Float),

        // --- math::* (Native C math.h bindings) ---
        "math::sin" | "math::cos" | "math::tan"
        | "math::sqrt" | "math::pow" | "math::abs"
        | "math::floor" | "math::ceil" | "math::exp" | "math::log" => Some(BuiltinRetType::Float),

        _ => None,
    }
}
