//! What gives Carbon its dusk look beside the colours of `CarbonTheme`: the
//! same colours for Feathers controls, the heading font, and the backdrops.

use bevy::{
    feathers::{
        constants::fonts,
        controls::ButtonVariant,
        dark_theme::create_dark_theme,
        font_styles::InheritableFont,
        theme::{SemanticToken, SurfaceLevel, ThemeProps},
        tokens::{self, semantic},
    },
    platform::collections::HashMap,
    prelude::*,
};

use crate::CarbonTheme;

/// Text and marks on the accent colour, and the filled part of a slider, which
/// has light text on it.
const ON_ACCENT: SemanticToken = SemanticToken::new_static("carbon.on-accent");
const BAR: SemanticToken = SemanticToken::new_static("carbon.bar");
const BAR_HOVER: SemanticToken = SemanticToken::new_static("carbon.bar.hover");
const THUMB: SemanticToken = SemanticToken::new_static("carbon.thumb");

const HEADING_FACE: &str = "ui/fonts/SairaSemiCondensed-SemiBold.ttf";
const NARROW_FACE: &str = "ui/fonts/SairaSemiCondensed-Medium.ttf";

/// The theme of Feathers controls, for `UiTheme`.
pub fn control_theme() -> ThemeProps {
    let theme = CarbonTheme::default();
    let mut props = create_dark_theme();
    let field = theme.surface_deep;
    let solid = theme.panel_raised;
    let item = theme.panel_alt;
    props.semantic_base.extend([
        (semantic::SURFACE_WINDOW, theme.page),
        (semantic::SURFACE_PANE_BODY, theme.panel),
        (semantic::SURFACE_PANE_HEADER, theme.panel_alt),
        (semantic::SURFACE_SUBPANE_BODY, theme.panel_alt),
        (semantic::SURFACE_SUBPANE_HEADER, theme.panel_raised),
        (semantic::SURFACE_GROUP, theme.panel_alt),
        (semantic::SURFACE_DIALOG, theme.panel),
        (semantic::SURFACE_MENU, theme.panel_alt),
        (semantic::BORDER_DEFAULT, theme.line_strong),
        (semantic::TEXT_DEFAULT, theme.ink),
        (semantic::TEXT_DIM, theme.muted),
        (semantic::TEXT_DISABLED, theme.quiet.with_alpha(0.7)),
        (semantic::TEXT_ON_ACCENT, theme.ink),
        (semantic::FILL_ACCENT_DEFAULT, theme.accent),
        (semantic::FILL_ACCENT_HOVER, theme.accent_hover),
        (semantic::FILL_ACCENT_PRESSED, theme.accent_hover),
        (semantic::FILL_ACCENT_DISABLED, solid.with_alpha(0.6)),
        (semantic::FILL_SOLID_DEFAULT, solid),
        (semantic::FILL_SOLID_HOVER, solid.lighter(0.06)),
        (semantic::FILL_SOLID_PRESSED, solid.lighter(0.1)),
        (semantic::FILL_SOLID_DISABLED, item.with_alpha(0.7)),
        (semantic::FILL_ITEM_HOVER, solid),
        (semantic::FILL_ITEM_PRESSED, solid.lighter(0.06)),
        (semantic::FILL_FIELD_DEFAULT, field),
        (semantic::FILL_FIELD_HOVER, field.lighter(0.03)),
        (semantic::FILL_FIELD_PRESSED, field.lighter(0.05)),
        (semantic::FOCUS_RING, theme.accent.with_alpha(0.8)),
        (ON_ACCENT, theme.on_accent),
        (BAR, theme.bar),
        (BAR_HOVER, theme.bar.lighter(0.05)),
        (THUMB, theme.line_strong),
    ]);
    // The same on every surface: fields are sunk into it, buttons stand out.
    props.semantic_overrides = HashMap::from([(
        SurfaceLevel::Highest,
        HashMap::from([(semantic::FILL_SOLID_DEFAULT, solid.lighter(0.04))]),
    )]);
    props.token_assignments.extend([
        (tokens::BUTTON_PRIMARY_TEXT, ON_ACCENT),
        (tokens::CHECKBOX_MARK, ON_ACCENT),
        (tokens::SWITCH_SLIDE_BG_CHECKED, ON_ACCENT),
        (tokens::SWITCH_SLIDE_BG_CHECKED_HOVER, ON_ACCENT),
        (tokens::SWITCH_SLIDE_BG_CHECKED_PRESSED, ON_ACCENT),
        (tokens::SWITCH_SLIDE_BORDER_CHECKED, ON_ACCENT),
        (tokens::SWITCH_SLIDE_BORDER_CHECKED_HOVER, ON_ACCENT),
        (tokens::SWITCH_SLIDE_BORDER_CHECKED_PRESSED, ON_ACCENT),
        (tokens::SLIDER_BAR, BAR),
        (tokens::SLIDER_BAR_HOVER, BAR_HOVER),
        (tokens::SLIDER_BAR_PRESSED, BAR_HOVER),
        (tokens::SCROLLBAR_THUMB, THUMB),
        (tokens::TEXT_INPUT_SELECTION, BAR),
    ]);
    props
}

/// The narrow font of headings, figures and the HUD. Carbon's own stands in
/// for letters it lacks, such as Greek and Cyrillic.
pub fn narrow_font(assets: &AssetServer, heavy: bool, size: f32) -> TextFont {
    let face = if heavy { HEADING_FACE } else { NARROW_FACE };
    TextFont {
        font: FontSource::List(vec![
            FontSource::Handle(assets.load(face)),
            FontSource::Handle(Handle::default()),
        ]),
        font_size: FontSize::Px(size),
        ..default()
    }
}

/// Dark text on the accent colour looks thinner than light text on dark, so
/// such buttons and tabs have a bold label.
pub(crate) fn embolden_filled_buttons(
    changed: Query<(Entity, &ButtonVariant, &InheritableFont), Changed<ButtonVariant>>,
    assets: Res<AssetServer>,
    mut commands: Commands,
) {
    for (entity, variant, font) in &changed {
        let face = if *variant == ButtonVariant::Primary {
            fonts::BOLD
        } else {
            fonts::REGULAR
        };
        let font = InheritableFont {
            font: assets.load(face),
            ..font.clone()
        };
        commands.entity(entity).insert(font);
    }
}

/// Fonts kept loaded, so text that is the first to use one does not come up
/// blank.
#[derive(Resource)]
pub(crate) struct HeldFonts(
    #[expect(dead_code, reason = "only keeps them loaded")] [Handle<Font>; 4],
);

pub(crate) fn hold_fonts(assets: Res<AssetServer>, mut commands: Commands) {
    let faces = [HEADING_FACE, NARROW_FACE, fonts::REGULAR, fonts::BOLD];
    commands.insert_resource(HeldFonts(faces.map(|face| assets.load(face))));
}

/// `narrow_font` for headings, as a template of a text's `TextFont`.
pub fn heading(size: f32) -> impl Scene {
    bsn! {
        template(move |ctx| Ok(narrow_font(ctx.resource::<AssetServer>(), true, size)))
    }
}

/// The ground of a menu at the left edge, which runs out to the right.
pub(crate) fn menu_shade(theme: &CarbonTheme) -> BackgroundGradient {
    let shade = theme.panel;
    LinearGradient::to_right(vec![
        ColorStop::new(shade, percent(0)),
        ColorStop::new(shade.with_alpha(0.985), percent(55)),
        ColorStop::new(shade.with_alpha(0.0), percent(100)),
    ])
    .into()
}

/// The line under a window's title, which runs out to the right.
pub(crate) fn title_line(theme: &CarbonTheme) -> BackgroundGradient {
    LinearGradient::to_right(vec![
        ColorStop::new(theme.accent, percent(0)),
        ColorStop::new(theme.accent.with_alpha(0.35), percent(30)),
        ColorStop::new(theme.accent.with_alpha(0.0), percent(100)),
    ])
    .into()
}
