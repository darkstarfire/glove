//! The functions of poppler-glib, cairo and glib the reader uses, loaded at run time (no
//! `-dev` package to build, and a system without the library still opens PDFs the old way).
//! Only this file and `engine.rs` touch them.

#![allow(non_camel_case_types, clippy::missing_safety_doc, unsafe_op_in_unsafe_fn, dead_code)]

use std::ffi::{c_char, c_double, c_int, c_uint, c_void};
use std::sync::OnceLock;

pub type Ptr = *mut c_void;

#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct PRect {
    pub x1: c_double,
    pub y1: c_double,
    pub x2: c_double,
    pub y2: c_double,
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct PPoint {
    pub x: c_double,
    pub y: c_double,
}

/// The four corners of a piece of marked text (PDF coordinates): top left, top right,
/// bottom left, bottom right.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct PQuad {
    pub p1: PPoint,
    pub p2: PPoint,
    pub p3: PPoint,
    pub p4: PPoint,
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct PColor {
    pub red: u16,
    pub green: u16,
    pub blue: u16,
}

#[repr(C)]
pub struct GError {
    pub domain: u32,
    pub code: c_int,
    pub message: *mut c_char,
}

#[repr(C)]
pub struct GList {
    pub data: Ptr,
    pub next: *mut GList,
    pub prev: *mut GList,
}

#[repr(C)]
pub struct GArray {
    pub data: *mut c_char,
    pub len: c_uint,
}

#[repr(C)]
pub struct AnnotMapping {
    pub area: PRect,
    pub annot: Ptr,
}

#[repr(C)]
pub struct LinkMapping {
    pub area: PRect,
    pub action: *mut Action,
}

/// The start every member of the `PopplerAction` union shares, plus the field that follows
/// it in the two kinds read here (a destination or an address).
#[repr(C)]
pub struct Action {
    pub kind: c_int,
    pub title: *mut c_char,
    /// `dest` (go to) or `uri` (address), by `kind`.
    pub target: Ptr,
    /// The named destination of a "go to" (older files).
    pub named: *mut c_char,
}

#[repr(C)]
pub struct Dest {
    pub kind: c_int,
    pub page_num: c_int,
    pub left: c_double,
    pub bottom: c_double,
    pub right: c_double,
    pub top: c_double,
    pub zoom: c_double,
    pub named_dest: *mut c_char,
    pub change: c_uint,
}

pub const ACTION_GOTO_DEST: c_int = 2;
pub const ACTION_URI: c_int = 5;
pub const DEST_NAMED: c_int = 8;

pub const ANNOT_TEXT: c_int = 1;
pub const ANNOT_HIGHLIGHT: c_int = 9;
pub const ANNOT_UNDERLINE: c_int = 10;
pub const ANNOT_SQUIGGLY: c_int = 11;
pub const ANNOT_STRIKE_OUT: c_int = 12;

pub const CAIRO_FORMAT_ARGB32: c_int = 0;
pub const CAIRO_FORMAT_RGB24: c_int = 1;

macro_rules! api {
    ($( $lib:ident: fn $name:ident($($a:ty),*) $(-> $r:ty)?; )*) => {
        pub struct Api {
            $(pub $name: unsafe extern "C" fn($($a),*) $(-> $r)?,)*
        }
        impl Api {
            unsafe fn load(l: &Libs) -> Result<Self, String> {
                Ok(Self {
                    $($name: *l.$lib.get::<unsafe extern "C" fn($($a),*) $(-> $r)?>(concat!(stringify!($name), "\0").as_bytes()).map_err(|e| e.to_string())?,)*
                })
            }
        }
    };
}

struct Libs {
    poppler: libloading::Library,
    cairo: libloading::Library,
    glib: libloading::Library,
    gobject: libloading::Library,
}

api! {
    poppler: fn poppler_document_new_from_file(*const c_char, *const c_char, *mut *mut GError) -> Ptr;
    poppler: fn poppler_document_get_n_pages(Ptr) -> c_int;
    poppler: fn poppler_document_get_page(Ptr, c_int) -> Ptr;
    poppler: fn poppler_document_get_id(Ptr, *mut *mut c_char, *mut *mut c_char) -> c_int;
    poppler: fn poppler_document_get_title(Ptr) -> *mut c_char;
    poppler: fn poppler_document_get_permissions(Ptr) -> c_uint;
    poppler: fn poppler_document_save(Ptr, *const c_char, *mut *mut GError) -> c_int;
    poppler: fn poppler_document_find_dest(Ptr, *const c_char) -> *mut Dest;
    poppler: fn poppler_dest_free(*mut Dest);
    poppler: fn poppler_page_get_size(Ptr, *mut c_double, *mut c_double);
    poppler: fn poppler_page_render(Ptr, Ptr);
    poppler: fn poppler_page_get_text(Ptr) -> *mut c_char;
    poppler: fn poppler_page_get_text_layout(Ptr, *mut *mut PRect, *mut c_uint) -> c_int;
    poppler: fn poppler_page_get_annot_mapping(Ptr) -> *mut GList;
    poppler: fn poppler_page_free_annot_mapping(*mut GList);
    poppler: fn poppler_page_add_annot(Ptr, Ptr);
    poppler: fn poppler_page_remove_annot(Ptr, Ptr);
    poppler: fn poppler_page_get_link_mapping(Ptr) -> *mut GList;
    poppler: fn poppler_page_free_link_mapping(*mut GList);
    poppler: fn poppler_annot_get_annot_type(Ptr) -> c_int;
    poppler: fn poppler_annot_get_contents(Ptr) -> *mut c_char;
    poppler: fn poppler_annot_set_contents(Ptr, *const c_char);
    poppler: fn poppler_annot_get_color(Ptr) -> *mut PColor;
    poppler: fn poppler_annot_set_color(Ptr, *mut PColor);
    poppler: fn poppler_annot_get_modified(Ptr) -> *mut c_char;
    poppler: fn poppler_annot_markup_get_label(Ptr) -> *mut c_char;
    poppler: fn poppler_annot_markup_set_label(Ptr, *const c_char);
    poppler: fn poppler_annot_text_markup_new_highlight(Ptr, *mut PRect, *mut GArray) -> Ptr;
    poppler: fn poppler_annot_text_markup_new_underline(Ptr, *mut PRect, *mut GArray) -> Ptr;
    poppler: fn poppler_annot_text_markup_new_strikeout(Ptr, *mut PRect, *mut GArray) -> Ptr;
    poppler: fn poppler_annot_text_markup_new_squiggly(Ptr, *mut PRect, *mut GArray) -> Ptr;
    poppler: fn poppler_annot_text_markup_get_quadrilaterals(Ptr) -> *mut GArray;
    poppler: fn poppler_annot_text_new(Ptr, *mut PRect) -> Ptr;
    poppler: fn poppler_index_iter_new(Ptr) -> Ptr;
    poppler: fn poppler_index_iter_get_action(Ptr) -> *mut Action;
    poppler: fn poppler_index_iter_get_child(Ptr) -> Ptr;
    poppler: fn poppler_index_iter_next(Ptr) -> c_int;
    poppler: fn poppler_index_iter_free(Ptr);
    poppler: fn poppler_action_free(*mut Action);
    poppler: fn poppler_get_version() -> *const c_char;
    glib: fn g_free(Ptr);
    glib: fn g_error_free(*mut GError);
    glib: fn g_array_new(c_int, c_int, c_uint) -> *mut GArray;
    glib: fn g_array_append_vals(*mut GArray, *const c_void, c_uint) -> *mut GArray;
    glib: fn g_array_unref(*mut GArray);
    glib: fn g_filename_to_uri(*const c_char, *const c_char, *mut *mut GError) -> *mut c_char;
    gobject: fn g_object_unref(Ptr);
    cairo: fn cairo_image_surface_create_for_data(*mut u8, c_int, c_int, c_int, c_int) -> Ptr;
    cairo: fn cairo_create(Ptr) -> Ptr;
    cairo: fn cairo_destroy(Ptr);
    cairo: fn cairo_surface_destroy(Ptr);
    cairo: fn cairo_surface_flush(Ptr);
    cairo: fn cairo_surface_finish(Ptr);
    cairo: fn cairo_translate(Ptr, c_double, c_double);
    cairo: fn cairo_scale(Ptr, c_double, c_double);
    cairo: fn cairo_set_source_rgb(Ptr, c_double, c_double, c_double);
    cairo: fn cairo_paint(Ptr);
    cairo: fn cairo_pdf_surface_create(*const c_char, c_double, c_double) -> Ptr;
    cairo: fn cairo_pdf_surface_add_outline(Ptr, c_int, *const c_char, *const c_char, c_int) -> c_int;
    cairo: fn cairo_set_font_size(Ptr, c_double);
    cairo: fn cairo_move_to(Ptr, c_double, c_double);
    cairo: fn cairo_show_text(Ptr, *const c_char);
    cairo: fn cairo_show_page(Ptr);
    cairo: fn cairo_tag_begin(Ptr, *const c_char, *const c_char);
    cairo: fn cairo_tag_end(Ptr, *const c_char);
}

// The pointers are plain C functions of libraries that stay loaded for the whole process.
unsafe impl Send for Api {}
unsafe impl Sync for Api {}

/// The libraries, loaded once. `Err` (kept) says why a PDF opens the old way.
pub fn api() -> Result<&'static Api, &'static str> {
    static API: OnceLock<Result<Api, String>> = OnceLock::new();
    API.get_or_init(|| unsafe {
        let open = |names: &[&str]| -> Result<libloading::Library, String> {
            let mut last = String::new();
            for n in names {
                match libloading::Library::new(n) {
                    Ok(l) => return Ok(l),
                    Err(e) => last = e.to_string(),
                }
            }
            Err(last)
        };
        let libs = Libs {
            poppler: open(&["libpoppler-glib.so.8", "libpoppler-glib.so"])?,
            cairo: open(&["libcairo.so.2", "libcairo.so"])?,
            glib: open(&["libglib-2.0.so.0", "libglib-2.0.so"])?,
            gobject: open(&["libgobject-2.0.so.0", "libgobject-2.0.so"])?,
        };
        let api = Api::load(&libs)?;
        // Never unloaded: the function pointers above live as long as the process.
        std::mem::forget(libs);
        Ok(api)
    })
    .as_ref()
    .map_err(|e| e.as_str())
}

/// A string of glib copied and freed (`None` for null).
pub unsafe fn take_string(a: &Api, p: *mut c_char) -> Option<String> {
    if p.is_null() {
        return None;
    }
    let s = std::ffi::CStr::from_ptr(p).to_string_lossy().into_owned();
    (a.g_free)(p as Ptr);
    Some(s)
}

/// The message of a glib error, which is freed.
pub unsafe fn take_error(a: &Api, e: *mut GError) -> String {
    if e.is_null() {
        return String::new();
    }
    let m = if (*e).message.is_null() { String::new() } else { std::ffi::CStr::from_ptr((*e).message).to_string_lossy().into_owned() };
    (a.g_error_free)(e);
    m
}
