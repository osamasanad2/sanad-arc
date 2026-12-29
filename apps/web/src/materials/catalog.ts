// SA-039 material catalog. Photo textures: Poly Haven CC0 (see
// docs/development/materials-licenses.md). Entries without a texture
// are labelled procedural colors. Texture bytes live in textures.ts
// (lazy chunk) so the main bundle stays sane.
export interface CatalogMaterial { key: string; name: string; category: string;
  coreCategory: string; roughness: number; metalness: number; repeatM: number;
  color: string | null; opacity: number | null; source: string; }
export const MATERIAL_CATEGORIES = ["all","concrete","brick","block","stone","wood","metal","glass","ceramic","paint","plaster","asphalt","ground","fabric","plastic"];
export const MATERIAL_CATALOG: CatalogMaterial[] = [
  { key: "brushed_concrete", name: "Concrete Smooth", category: "concrete", coreCategory: "concrete", roughness: 0.9, metalness: 0, repeatM: 2, color: null, opacity: null, source: "Poly Haven brushed_concrete (CC0)" },
  { key: "concrete", name: "Concrete Wall", category: "concrete", coreCategory: "concrete", roughness: 0.95, metalness: 0, repeatM: 3, color: null, opacity: null, source: "Poly Haven concrete (CC0)" },
  { key: "brick_wall_001", name: "Red Brick", category: "brick", coreCategory: "masonry", roughness: 0.9, metalness: 0, repeatM: 2, color: null, opacity: null, source: "Poly Haven brick_wall_001 (CC0)" },
  { key: "yellow_brick", name: "Yellow Brick", category: "brick", coreCategory: "masonry", roughness: 0.9, metalness: 0, repeatM: 2, color: null, opacity: null, source: "Poly Haven yellow_brick (CC0)" },
  { key: "concrete_block_wall", name: "Concrete Block", category: "block", coreCategory: "masonry", roughness: 0.95, metalness: 0, repeatM: 2.4, color: null, opacity: null, source: "Poly Haven concrete_block_wall (CC0)" },
  { key: "marble_01", name: "Marble", category: "stone", coreCategory: "stone", roughness: 0.25, metalness: 0, repeatM: 2, color: null, opacity: null, source: "Poly Haven marble_01 (CC0)" },
  { key: "granite_tile", name: "Granite Tile", category: "stone", coreCategory: "stone", roughness: 0.3, metalness: 0, repeatM: 2, color: null, opacity: null, source: "Poly Haven granite_tile (CC0)" },
  { key: "rustic_stone_wall", name: "Rustic Stone Wall", category: "stone", coreCategory: "stone", roughness: 0.95, metalness: 0, repeatM: 3, color: null, opacity: null, source: "Poly Haven rustic_stone_wall (CC0)" },
  { key: "wood_floor", name: "Wood Floor", category: "wood", coreCategory: "timber", roughness: 0.6, metalness: 0, repeatM: 3, color: null, opacity: null, source: "Poly Haven wood_floor (CC0)" },
  { key: "oak_veneer_01", name: "Oak Veneer", category: "wood", coreCategory: "timber", roughness: 0.55, metalness: 0, repeatM: 2, color: null, opacity: null, source: "Poly Haven oak_veneer_01 (CC0)" },
  { key: "american_walnut_veneer", name: "Walnut Veneer", category: "wood", coreCategory: "timber", roughness: 0.5, metalness: 0, repeatM: 2, color: null, opacity: null, source: "Poly Haven american_walnut_veneer (CC0)" },
  { key: "wooden_planks", name: "Wood Planks", category: "wood", coreCategory: "timber", roughness: 0.8, metalness: 0, repeatM: 3, color: null, opacity: null, source: "Poly Haven wooden_planks (CC0)" },
  { key: "metal_plate", name: "Metal Plate", category: "metal", coreCategory: "metal", roughness: 0.45, metalness: 0.9, repeatM: 2, color: null, opacity: null, source: "Poly Haven metal_plate (CC0)" },
  { key: "rusty_metal_02", name: "Rusty Metal", category: "metal", coreCategory: "metal", roughness: 0.8, metalness: 0.6, repeatM: 2, color: null, opacity: null, source: "Poly Haven rusty_metal_02 (CC0)" },
  { key: "box_profile_metal_sheet", name: "Corrugated Sheet", category: "metal", coreCategory: "metal", roughness: 0.5, metalness: 0.8, repeatM: 3, color: null, opacity: null, source: "Poly Haven box_profile_metal_sheet (CC0)" },
  { key: "marble_tiles", name: "Marble Tiles", category: "ceramic", coreCategory: "ceramic", roughness: 0.2, metalness: 0, repeatM: 2, color: null, opacity: null, source: "Poly Haven marble_tiles (CC0)" },
  { key: "blue_floor_tiles_01", name: "Blue Floor Tiles", category: "ceramic", coreCategory: "ceramic", roughness: 0.35, metalness: 0, repeatM: 2, color: null, opacity: null, source: "Poly Haven blue_floor_tiles_01 (CC0)" },
  { key: "clay_roof_tiles", name: "Clay Roof Tiles", category: "ceramic", coreCategory: "ceramic", roughness: 0.85, metalness: 0, repeatM: 3, color: null, opacity: null, source: "Poly Haven clay_roof_tiles (CC0)" },
  { key: "beige_wall_001", name: "Beige Plaster", category: "plaster", coreCategory: "plaster", roughness: 0.95, metalness: 0, repeatM: 3, color: null, opacity: null, source: "Poly Haven beige_wall_001 (CC0)" },
  { key: "grey_plaster", name: "Grey Plaster", category: "plaster", coreCategory: "plaster", roughness: 0.95, metalness: 0, repeatM: 3, color: null, opacity: null, source: "Poly Haven grey_plaster (CC0)" },
  { key: "asphalt_01", name: "Asphalt", category: "asphalt", coreCategory: "asphalt", roughness: 0.95, metalness: 0, repeatM: 4, color: null, opacity: null, source: "Poly Haven asphalt_01 (CC0)" },
  { key: "leafy_grass", name: "Grass", category: "ground", coreCategory: "ground", roughness: 1, metalness: 0, repeatM: 4, color: null, opacity: null, source: "Poly Haven leafy_grass (CC0)" },
  { key: "aerial_beach_01", name: "Sand", category: "ground", coreCategory: "ground", roughness: 1, metalness: 0, repeatM: 6, color: null, opacity: null, source: "Poly Haven aerial_beach_01 (CC0)" },
  { key: "denim_fabric", name: "Denim Fabric", category: "fabric", coreCategory: "fabric", roughness: 0.95, metalness: 0, repeatM: 1, color: null, opacity: null, source: "Poly Haven denim_fabric (CC0)" },
  { key: "brown_leather", name: "Brown Leather", category: "fabric", coreCategory: "fabric", roughness: 0.7, metalness: 0, repeatM: 1, color: null, opacity: null, source: "Poly Haven brown_leather (CC0)" },
  { key: "wool_boucle", name: "Wool Boucle", category: "fabric", coreCategory: "fabric", roughness: 1, metalness: 0, repeatM: 1, color: null, opacity: null, source: "Poly Haven wool_boucle (CC0)" },
  { key: "clear_glass", name: "Clear Glass", category: "glass", coreCategory: "glass", roughness: 0.08, metalness: 0.1, repeatM: 1, color: "#a8d8f0", opacity: 0.35, source: "procedural color (no photo)" },
  { key: "tinted_glass", name: "Tinted Glass", category: "glass", coreCategory: "glass", roughness: 0.08, metalness: 0.1, repeatM: 1, color: "#3a6b7a", opacity: 0.55, source: "procedural color (no photo)" },
  { key: "polished_steel", name: "Polished Steel", category: "metal", coreCategory: "metal", roughness: 0.25, metalness: 1, repeatM: 1, color: "#c8ccd2", opacity: null, source: "procedural color (no photo)" },
  { key: "aluminum", name: "Aluminum", category: "metal", coreCategory: "metal", roughness: 0.4, metalness: 0.9, repeatM: 1, color: "#d4d8dc", opacity: null, source: "procedural color (no photo)" },
  { key: "copper", name: "Copper", category: "metal", coreCategory: "metal", roughness: 0.35, metalness: 1, repeatM: 1, color: "#b87333", opacity: null, source: "procedural color (no photo)" },
  { key: "paint_white", name: "Paint White", category: "paint", coreCategory: "paint", roughness: 0.85, metalness: 0, repeatM: 1, color: "#f5f2ec", opacity: null, source: "procedural color (no photo)" },
  { key: "paint_sage", name: "Paint Sage", category: "paint", coreCategory: "paint", roughness: 0.85, metalness: 0, repeatM: 1, color: "#9caf88", opacity: null, source: "procedural color (no photo)" },
  { key: "paint_terracotta", name: "Paint Terracotta", category: "paint", coreCategory: "paint", roughness: 0.85, metalness: 0, repeatM: 1, color: "#c96f4a", opacity: null, source: "procedural color (no photo)" },
  { key: "paint_navy", name: "Paint Navy", category: "paint", coreCategory: "paint", roughness: 0.8, metalness: 0, repeatM: 1, color: "#274156", opacity: null, source: "procedural color (no photo)" },
  { key: "paint_sand", name: "Paint Sand", category: "paint", coreCategory: "paint", roughness: 0.85, metalness: 0, repeatM: 1, color: "#d9c29a", opacity: null, source: "procedural color (no photo)" },
  { key: "porcelain_white", name: "Porcelain White", category: "ceramic", coreCategory: "ceramic", roughness: 0.15, metalness: 0, repeatM: 1, color: "#fafafa", opacity: null, source: "procedural color (no photo)" },
  { key: "plastic_matte", name: "Plastic Matte", category: "plastic", coreCategory: "plastic", roughness: 0.6, metalness: 0, repeatM: 1, color: "#e8e8e8", opacity: null, source: "procedural color (no photo)" },
  { key: "plastic_blue", name: "Plastic Blue", category: "plastic", coreCategory: "plastic", roughness: 0.5, metalness: 0, repeatM: 1, color: "#2e6fb7", opacity: null, source: "procedural color (no photo)" },
  { key: "soil", name: "Soil", category: "ground", coreCategory: "ground", roughness: 1, metalness: 0, repeatM: 3, color: "#5d4630", opacity: null, source: "procedural color (no photo)" },
  { key: "pine", name: "Pine", category: "wood", coreCategory: "timber", roughness: 0.7, metalness: 0, repeatM: 2, color: "#d9b382", opacity: null, source: "procedural color (no photo)" },
  { key: "black_granite", name: "Black Granite", category: "stone", coreCategory: "stone", roughness: 0.2, metalness: 0, repeatM: 2, color: "#23262a", opacity: null, source: "procedural color (no photo)" },
];
