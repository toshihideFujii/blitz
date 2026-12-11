
#![allow(dead_code)]

pub struct StackFrameId {
  value: i64
}

impl StackFrameId {
  pub fn new() -> Self {
    StackFrameId { value: 0 }
  }
}

// Describes a stack frame.
pub struct HloStackFrame {
  file_name: String,
  function_name: String,
  line: i64,
  column: i64,
  end_line: i64,
  end_column: i64,
  parent_frame_id: StackFrameId
}

impl HloStackFrame {
  pub fn new() -> Self {
    HloStackFrame {
      file_name: String::new(),
      function_name: String::new(),
      line: 0,
      column: 0,
      end_line: 0,
      end_column: 0,
      parent_frame_id: StackFrameId::new()
    }
  }

  pub fn empty(&self) -> bool {
    self.line == 0 && self.column == 0 && self.end_line == 0 &&
    self.end_column == 0 && self.file_name.is_empty() &&
    self.function_name.is_empty()
  }

  pub fn absl_stringify() {
    unimplemented!()
  }
}

// Wrapper class for HloModuleMetadataProto to avoid allowing callers to mutate
// arbitrary fields. Specifically, callers cannot set timestamps or ids or
// set the fields of any pass not currently running.
#[derive(Clone, PartialEq)]
pub struct HloModuleMetadata {
  next_pass_id: i64
}

impl HloModuleMetadata {
  pub fn default() -> Self {
    HloModuleMetadata { next_pass_id: 0 }    
  }
  
  pub fn new() {}
  pub fn proto() {}
  pub fn record_pass_start() {}
  pub fn record_pass_end() {}
  pub fn prepartitioning_metadata() {}
  pub fn set_prepartitioning_metadata() {}
  pub fn set_module_group_name() {}
  pub fn set_canonical_module_id() {}
  pub fn add_partitioning_module_id() {}
  pub fn current_pass_id() {}
  pub fn set_current_pass_name() {}
  pub fn set_current_pass_pipeline_name() {}
  pub fn add_current_pass_dump_filename() {}
  pub fn set_current_pass_module_changed() {}
  pub fn set_current_pass_module_id() {}
  pub fn add_current_pass_module_group_module_id() {}
}