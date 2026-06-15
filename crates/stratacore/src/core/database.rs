use std::path::Path;

use rocksdb::{BlockBasedOptions, Cache, DBCompressionType, Options, DB};

/// Open the primary embedded store with laptop-oriented memory bounds.
pub fn open_primary_store(path: &Path) -> anyhow::Result<std::sync::Arc<DB>> {
    let mut block = BlockBasedOptions::default();
    block.set_block_cache(&Cache::new_lru_cache(64 * 1024 * 1024));

    let mut opts = Options::default();
    opts.create_if_missing(true);
    opts.set_block_based_table_factory(&block);
    opts.set_write_buffer_size(32 * 1024 * 1024);
    opts.set_max_write_buffer_number(2);
    opts.set_max_background_jobs(2);
    opts.set_compression_type(DBCompressionType::Lz4);

    Ok(std::sync::Arc::new(DB::open(&opts, path)?))
}
