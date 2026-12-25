//! Writes the tokens of a recipe to a folder. Without a code it gives the default, which is what
//! `templates/` holds: `cargo run -p trueline-recipe --example templates -- templates`

use std::path::Path;
use trueline_recipe::Recipe;
use trueline_tokens::dtcg;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let folder = args.first().ok_or("name the folder to write to")?;
    let recipe = args.get(1).map_or_else(|| Ok(Recipe::default()), |code| Recipe::from_code(code))?;
    let design = recipe.design();
    for (name, file) in &design.files {
        let path = Path::new(folder).join(name);
        std::fs::create_dir_all(path.parent().ok_or("no folder")?)?;
        std::fs::write(path, dtcg::format(file))?;
    }
    for note in design.notes {
        println!("{note}");
    }
    Ok(())
}
