//! Bundled classic scientific benchmark datasets (generated in-memory; no network needed).
//!
//! - **Fisher's Iris** (1936): 150 flowers × 5 columns (`sepal_length`, `sepal_width`,
//!   `petal_length`, `petal_width`, `species`).
//! - **ToothGrowth** (Crampton, 1947): 60 guinea pigs × 3 columns (`length_um`, `supplement`,
//!   `dose_mg`).
//! - **Student's Sleep** (Gosset, 1908): 20 paired observations × 3 columns (`subject`, `drug`,
//!   `extra_hours`).

use garnish_core::{ColumnData, ColumnMeta, Role, Table};

/// Real 150-row Fisher's Iris dataset (Anderson 1935 / Fisher 1936).
pub fn iris_table() -> Option<Table> {
    #[rustfmt::skip]
    const ROWS: &[(f64, f64, f64, f64, &str)] = &[
        // Iris-setosa (50)
        (5.1,3.5,1.4,0.2,"setosa"),(4.9,3.0,1.4,0.2,"setosa"),(4.7,3.2,1.3,0.2,"setosa"),(4.6,3.1,1.5,0.2,"setosa"),(5.0,3.6,1.4,0.2,"setosa"),
        (5.4,3.9,1.7,0.4,"setosa"),(4.6,3.4,1.4,0.3,"setosa"),(5.0,3.4,1.5,0.2,"setosa"),(4.4,2.9,1.4,0.2,"setosa"),(4.9,3.1,1.5,0.1,"setosa"),
        (5.4,3.7,1.5,0.2,"setosa"),(4.8,3.4,1.6,0.2,"setosa"),(4.8,3.0,1.4,0.1,"setosa"),(4.3,3.0,1.1,0.1,"setosa"),(5.8,4.0,1.2,0.2,"setosa"),
        (5.7,4.4,1.5,0.4,"setosa"),(5.4,3.9,1.3,0.4,"setosa"),(5.1,3.5,1.4,0.3,"setosa"),(5.7,3.8,1.7,0.3,"setosa"),(5.1,3.8,1.5,0.3,"setosa"),
        (5.4,3.4,1.7,0.2,"setosa"),(5.1,3.7,1.5,0.4,"setosa"),(4.6,3.6,1.0,0.2,"setosa"),(5.1,3.3,1.7,0.5,"setosa"),(4.8,3.4,1.9,0.2,"setosa"),
        (5.0,3.0,1.6,0.2,"setosa"),(5.0,3.4,1.6,0.4,"setosa"),(5.2,3.5,1.5,0.2,"setosa"),(5.2,3.4,1.4,0.2,"setosa"),(4.7,3.2,1.6,0.2,"setosa"),
        (4.8,3.1,1.6,0.2,"setosa"),(5.4,3.4,1.5,0.4,"setosa"),(5.2,4.1,1.5,0.1,"setosa"),(5.5,4.2,1.4,0.2,"setosa"),(4.9,3.1,1.5,0.2,"setosa"),
        (5.0,3.2,1.2,0.2,"setosa"),(5.5,3.5,1.3,0.2,"setosa"),(4.9,3.6,1.4,0.1,"setosa"),(4.4,3.0,1.3,0.2,"setosa"),(5.1,3.4,1.5,0.2,"setosa"),
        (5.0,3.5,1.3,0.3,"setosa"),(4.5,2.3,1.3,0.3,"setosa"),(4.4,3.2,1.3,0.2,"setosa"),(5.0,3.5,1.6,0.6,"setosa"),(5.1,3.8,1.9,0.4,"setosa"),
        (4.8,3.0,1.4,0.3,"setosa"),(5.1,3.8,1.6,0.2,"setosa"),(4.6,3.2,1.4,0.2,"setosa"),(5.3,3.7,1.5,0.2,"setosa"),(5.0,3.3,1.4,0.2,"setosa"),
        // Iris-versicolor (50)
        (7.0,3.2,4.7,1.4,"versicolor"),(6.4,3.2,4.5,1.5,"versicolor"),(6.9,3.1,4.9,1.5,"versicolor"),(5.5,2.3,4.0,1.3,"versicolor"),(6.5,2.8,4.6,1.5,"versicolor"),
        (5.7,2.8,4.5,1.3,"versicolor"),(6.3,3.3,4.7,1.6,"versicolor"),(4.9,2.4,3.3,1.0,"versicolor"),(6.6,2.9,4.6,1.3,"versicolor"),(5.2,2.7,3.9,1.4,"versicolor"),
        (5.0,2.0,3.5,1.0,"versicolor"),(5.9,3.0,4.2,1.5,"versicolor"),(6.0,2.2,4.0,1.0,"versicolor"),(6.1,2.9,4.7,1.4,"versicolor"),(5.6,2.9,3.6,1.3,"versicolor"),
        (6.7,3.1,4.4,1.4,"versicolor"),(5.6,3.0,4.5,1.5,"versicolor"),(5.8,2.7,4.1,1.0,"versicolor"),(6.2,2.2,4.5,1.5,"versicolor"),(5.6,2.5,3.9,1.1,"versicolor"),
        (5.9,3.2,4.8,1.8,"versicolor"),(6.1,2.8,4.0,1.3,"versicolor"),(6.3,2.5,4.9,1.5,"versicolor"),(6.1,2.8,4.7,1.2,"versicolor"),(6.4,2.9,4.3,1.3,"versicolor"),
        (6.6,3.0,4.4,1.4,"versicolor"),(6.8,2.8,4.8,1.4,"versicolor"),(6.7,3.0,5.0,1.7,"versicolor"),(6.0,2.9,4.5,1.5,"versicolor"),(5.7,2.6,3.5,1.0,"versicolor"),
        (5.5,2.4,3.8,1.1,"versicolor"),(5.5,2.4,3.7,1.0,"versicolor"),(5.8,2.7,3.9,1.2,"versicolor"),(6.0,2.7,5.1,1.6,"versicolor"),(5.4,3.0,4.5,1.5,"versicolor"),
        (6.0,3.4,4.5,1.6,"versicolor"),(6.7,3.1,4.7,1.5,"versicolor"),(6.3,2.3,4.4,1.3,"versicolor"),(5.6,3.0,4.1,1.3,"versicolor"),(5.5,2.5,4.0,1.3,"versicolor"),
        (5.5,2.6,4.4,1.2,"versicolor"),(6.1,3.0,4.6,1.4,"versicolor"),(5.8,2.6,4.0,1.2,"versicolor"),(5.0,2.3,3.3,1.0,"versicolor"),(5.6,2.7,4.2,1.3,"versicolor"),
        (5.7,3.0,4.2,1.2,"versicolor"),(5.7,2.9,4.2,1.3,"versicolor"),(6.2,2.9,4.3,1.3,"versicolor"),(5.1,2.5,3.0,1.1,"versicolor"),(5.7,2.8,4.1,1.3,"versicolor"),
        // Iris-virginica (50)
        (6.3,3.3,6.0,2.5,"virginica"),(5.8,2.7,5.1,1.9,"virginica"),(7.1,3.0,5.9,2.1,"virginica"),(6.3,2.9,5.6,1.8,"virginica"),(6.5,3.0,5.8,2.2,"virginica"),
        (7.6,3.0,6.6,2.1,"virginica"),(4.9,2.5,4.5,1.7,"virginica"),(7.3,2.9,6.3,1.8,"virginica"),(6.7,2.5,5.8,1.8,"virginica"),(7.2,3.6,6.1,2.5,"virginica"),
        (6.5,3.2,5.1,2.0,"virginica"),(6.4,2.7,5.3,1.9,"virginica"),(6.8,3.0,5.5,2.1,"virginica"),(5.7,2.5,5.0,2.0,"virginica"),(5.8,2.8,5.1,2.4,"virginica"),
        (6.4,3.2,5.3,2.3,"virginica"),(6.5,3.0,5.5,1.8,"virginica"),(7.7,3.8,6.7,2.2,"virginica"),(7.7,2.6,6.9,2.3,"virginica"),(6.0,2.2,5.0,1.5,"virginica"),
        (6.9,3.2,5.7,2.3,"virginica"),(5.6,2.8,4.9,2.0,"virginica"),(7.7,2.8,6.7,2.0,"virginica"),(6.3,2.7,4.9,1.8,"virginica"),(6.7,3.3,5.7,2.1,"virginica"),
        (7.2,3.2,6.0,1.8,"virginica"),(6.2,2.8,4.8,1.8,"virginica"),(6.1,3.0,4.9,1.8,"virginica"),(6.4,2.8,5.6,2.1,"virginica"),(7.2,3.0,5.8,1.6,"virginica"),
        (7.4,2.8,6.1,1.9,"virginica"),(7.9,3.8,6.4,2.0,"virginica"),(6.4,2.8,5.6,2.2,"virginica"),(6.3,2.8,5.1,1.5,"virginica"),(6.1,2.6,5.6,1.4,"virginica"),
        (7.7,3.0,6.1,2.3,"virginica"),(6.3,3.4,5.6,2.4,"virginica"),(6.4,3.1,5.5,1.8,"virginica"),(6.0,3.0,4.8,1.8,"virginica"),(6.9,3.1,5.4,2.1,"virginica"),
        (6.7,3.1,5.6,2.4,"virginica"),(6.9,3.1,5.1,2.3,"virginica"),(5.8,2.7,5.1,1.9,"virginica"),(6.8,3.2,5.9,2.3,"virginica"),(6.7,3.3,5.7,2.5,"virginica"),
        (6.7,3.0,5.2,2.3,"virginica"),(6.3,2.5,5.0,1.9,"virginica"),(6.5,3.0,5.2,2.0,"virginica"),(6.2,3.4,5.4,2.3,"virginica"),(5.9,3.0,5.1,1.8,"virginica"),
    ];

    let mut table = Table::from_columns(vec![
        ("sepal_length", ColumnData::F64(ROWS.iter().map(|r| r.0).collect())),
        ("sepal_width", ColumnData::F64(ROWS.iter().map(|r| r.1).collect())),
        ("petal_length", ColumnData::F64(ROWS.iter().map(|r| r.2).collect())),
        ("petal_width", ColumnData::F64(ROWS.iter().map(|r| r.3).collect())),
        ("species", ColumnData::Text(ROWS.iter().map(|r| r.4.to_string()).collect())),
    ])
    .ok()?;

    let _ = table.set_meta(
        "sepal_length",
        ColumnMeta { role: Role::Measure, unit: Some("cm".into()), label: Some("Sepal length".into()) },
    );
    let _ = table.set_meta(
        "sepal_width",
        ColumnMeta { role: Role::Measure, unit: Some("cm".into()), label: Some("Sepal width".into()) },
    );
    let _ = table.set_meta(
        "petal_length",
        ColumnMeta { role: Role::Measure, unit: Some("cm".into()), label: Some("Petal length".into()) },
    );
    let _ = table.set_meta(
        "petal_width",
        ColumnMeta { role: Role::Measure, unit: Some("cm".into()), label: Some("Petal width".into()) },
    );
    let _ = table.set_meta("species", ColumnMeta { role: Role::Group, unit: None, label: Some("Species".into()) });
    Some(table)
}

/// Real 60-row ToothGrowth dataset (Crampton, 1947): effect of Vitamin C on guinea pig tooth growth.
pub fn tooth_growth_table() -> Option<Table> {
    #[rustfmt::skip]
    const ROWS: &[(f64, &str, f64)] = &[
        (4.2,"VC",0.5),(11.5,"VC",0.5),(7.3,"VC",0.5),(5.8,"VC",0.5),(6.4,"VC",0.5),
        (10.0,"VC",0.5),(11.2,"VC",0.5),(11.2,"VC",0.5),(5.2,"VC",0.5),(7.0,"VC",0.5),
        (16.5,"VC",1.0),(16.5,"VC",1.0),(15.2,"VC",1.0),(17.3,"VC",1.0),(22.5,"VC",1.0),
        (17.3,"VC",1.0),(13.6,"VC",1.0),(14.5,"VC",1.0),(18.8,"VC",1.0),(15.5,"VC",1.0),
        (23.6,"VC",2.0),(18.5,"VC",2.0),(33.9,"VC",2.0),(25.5,"VC",2.0),(26.4,"VC",2.0),
        (32.5,"VC",2.0),(26.7,"VC",2.0),(21.5,"VC",2.0),(23.3,"VC",2.0),(29.5,"VC",2.0),
        (15.2,"OJ",0.5),(21.5,"OJ",0.5),(17.6,"OJ",0.5),(9.7,"OJ",0.5),(14.5,"OJ",0.5),
        (10.0,"OJ",0.5),(8.2,"OJ",0.5),(9.4,"OJ",0.5),(16.5,"OJ",0.5),(9.7,"OJ",0.5),
        (19.7,"OJ",1.0),(23.3,"OJ",1.0),(23.6,"OJ",1.0),(26.4,"OJ",1.0),(20.0,"OJ",1.0),
        (25.2,"OJ",1.0),(25.8,"OJ",1.0),(21.2,"OJ",1.0),(14.5,"OJ",1.0),(27.3,"OJ",1.0),
        (25.5,"OJ",2.0),(26.4,"OJ",2.0),(22.4,"OJ",2.0),(24.5,"OJ",2.0),(24.8,"OJ",2.0),
        (30.9,"OJ",2.0),(26.4,"OJ",2.0),(27.3,"OJ",2.0),(29.4,"OJ",2.0),(23.0,"OJ",2.0),
    ];

    let mut table = Table::from_columns(vec![
        ("length_um", ColumnData::F64(ROWS.iter().map(|r| r.0).collect())),
        ("supplement", ColumnData::Text(ROWS.iter().map(|r| r.1.to_string()).collect())),
        ("dose_mg", ColumnData::F64(ROWS.iter().map(|r| r.2).collect())),
    ])
    .ok()?;

    let _ = table.set_meta(
        "length_um",
        ColumnMeta { role: Role::Measure, unit: Some("µm".into()), label: Some("Odontoblast length".into()) },
    );
    let _ =
        table.set_meta("supplement", ColumnMeta { role: Role::Group, unit: None, label: Some("Supplement".into()) });
    let _ = table
        .set_meta("dose_mg", ColumnMeta { role: Role::Group, unit: Some("mg/day".into()), label: Some("Dose".into()) });
    Some(table)
}

/// Real 20-row Student's Sleep dataset (Cushny & Peebles 1905; Student 1908).
pub fn student_sleep_table() -> Option<Table> {
    #[rustfmt::skip]
    const ROWS: &[(&str, &str, f64)] = &[
        ("P01","Drug 1",0.7),("P02","Drug 1",-1.6),("P03","Drug 1",-0.2),("P04","Drug 1",-1.2),("P05","Drug 1",-0.1),
        ("P06","Drug 1",3.4),("P07","Drug 1",3.7),("P08","Drug 1",0.8),("P09","Drug 1",0.0),("P10","Drug 1",2.0),
        ("P01","Drug 2",1.9),("P02","Drug 2",0.8),("P03","Drug 2",1.1),("P04","Drug 2",0.1),("P05","Drug 2",-0.1),
        ("P06","Drug 2",4.4),("P07","Drug 2",5.5),("P08","Drug 2",1.6),("P09","Drug 2",4.6),("P10","Drug 2",3.4),
    ];

    let mut table = Table::from_columns(vec![
        ("patient", ColumnData::Text(ROWS.iter().map(|r| r.0.to_string()).collect())),
        ("drug", ColumnData::Text(ROWS.iter().map(|r| r.1.to_string()).collect())),
        ("extra_hours", ColumnData::F64(ROWS.iter().map(|r| r.2).collect())),
    ])
    .ok()?;

    let _ = table.set_meta("patient", ColumnMeta { role: Role::Id, unit: None, label: Some("Patient".into()) });
    let _ = table.set_meta("drug", ColumnMeta { role: Role::Group, unit: None, label: Some("Drug".into()) });
    let _ = table.set_meta(
        "extra_hours",
        ColumnMeta { role: Role::Measure, unit: Some("h".into()), label: Some("Extra sleep".into()) },
    );
    Some(table)
}

/// What an example's path starts with (`example:iris`): opened from memory, never from a file.
pub const EXAMPLE: &str = "example:";

/// The examples by name: `iris`, `tooth_growth`, `student_sleep`.
pub fn example(name: &str) -> Option<Table> {
    match name {
        "iris" => iris_table(),
        "tooth_growth" => tooth_growth_table(),
        "student_sleep" => student_sleep_table(),
        _ => None,
    }
}
