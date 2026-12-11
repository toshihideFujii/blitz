#![allow(dead_code)]

use common::{shape::Shape, shape_util::ShapeUtil, tuple_tree::{Node, TupleTree}};

use crate::{hlo_instruction::HloInstruction, hlo_opcode::HloOpcode};

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct OriginalArray {
  instruction_name: String,
  shape_index: Vec<i64>,
}

impl OriginalArray {
  pub fn default() -> Self {
    OriginalArray {
      instruction_name: String::new(),
      shape_index: Vec::new()
    }
  }

  pub fn new(name: String, shape_index: Vec<i64>) -> Self {
    OriginalArray { instruction_name: name, shape_index }
  }

  pub fn to_string(&self) -> String {
    let mut result = String::new();
    result.push_str("\"");
    result.push_str(&self.instruction_name);
    result.push_str("\"");
    if !self.shape_index.is_empty() {
      result.push_str(" ");
      result.push_str("{");
      let mut count = 1;
      for i in &self.shape_index {
        result.push_str(&i.to_string());
        if count == self.shape_index.len() { break; }
        result.push_str(",");
        count += 1;
      }
      result.push_str("}");
    }
    result
  }
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct OriginalValue {
  tree: TupleTree<Option<OriginalArray>>,
  call_hierarchy: Option<String>
}

impl OriginalValue {
  pub fn default() -> Self {
    OriginalValue {
      tree: TupleTree::default(),
      call_hierarchy: None
    }
  }

  pub fn new_from_root(
    root_node: &mut Node<Option<OriginalArray>>,
    call_hierarchy: Option<String>) -> Self
  {
    let mut instance = OriginalValue {
      tree: TupleTree::new_from_node(root_node),
      call_hierarchy
    };
    instance.clear_internal_node_values();
    instance
  }

  pub fn nw_from_tree(
    tree: TupleTree<Option<OriginalArray>>,
    call_hierarchy: Option<String>) -> Self
  {
    let mut instance = OriginalValue { tree, call_hierarchy };
    instance.clear_internal_node_values();
    instance
  }

  pub fn new_from_shape(
    _shape: &Shape, _call_hierarchy: Option<String>) -> Self
  {
    unimplemented!()
  }

  pub fn is_synthetic_call(&self) -> bool {
    self.call_hierarchy.is_some() &&
    self.call_hierarchy.as_ref().unwrap().is_empty()
  }

  pub fn to_string(&self) -> String {
    let node_or =
      self.tree().to_node(&vec![]);
    assert!(node_or.is_ok());

    let mut result = node_to_string(node_or.as_ref().unwrap());
    if self.call_hierarchy.is_some() {
      result.push_str(",[\"");
      result.push_str(self.call_hierarchy.as_ref().unwrap());
      result.push_str("\"]");
    }
    result
  }

  pub fn create_from_instruction(
    instruction: &HloInstruction, prefix: &String) -> Option<Self>
  {
    if instruction.shape().is_token() {
      return None;
    }
    if instruction.opcode() == HloOpcode::GetTupleElement {
      let tuple = instruction.operand(0);
      let tuple_original_value = tuple.original_value();
      if tuple_original_value.is_synthetic_call() {
        return None;
      }
      let mut original_value =
        OriginalValue::new_from_shape(instruction.shape(), None);
      let tuple_tree = tuple_original_value.tree();
      let mut has_original_value = false;
      let mut func =
        |index: &Vec<i64>, value: &mut Option<OriginalArray>|
      {
        let mut src_index = vec![instruction.tuple_index()];
        for i in index {
          src_index.push(*i);
        }
        *value = tuple_tree.element(&src_index).clone();
        if value.is_some() {
          has_original_value = true;
        }
      };
      original_value.mutable_tree().for_each_mutable_element(&mut func);
      if has_original_value {
        return Some(original_value);
      } else {
        return None;
      }
    }
    if instruction.opcode() == HloOpcode::Tuple {
      let mut original_value_vec = vec![];
      original_value_vec.clone_from(instruction.shape().dimensions_vec());
      let mut original_value = OriginalValue::nw_from_tree(
      TupleTree::new_from_leaf_value(Some(OriginalArray::new(String::new(),
      original_value_vec))),
      None);
      let mut has_original_value = false;
      for i in 0..instruction.operand_count() {
        let operand = instruction.operand(i);
        let op_original_value = operand.original_value();
        if op_original_value.is_synthetic_call() {
          continue;
        }
        let op_tree = op_original_value.tree();
        let mut func =
          |index: &Vec<i64>, value: &Option<OriginalArray>|
        {
          let mut dest_index = vec![i as i64];
          for j in index {
            dest_index.push(*j);
          }
          *original_value.mutable_tree().mutable_element(&dest_index) = value.clone();
          if value.is_some() {
            has_original_value = true;
          }
        };
        op_tree.for_each_element(&mut func);
      }
      if has_original_value {
        return Some(original_value);
      } else {
        return None;
      }
    }
    let mut call_hierarchy = String::new();
    if instruction.opcode() == HloOpcode::While {
      call_hierarchy.push_str(prefix);
      call_hierarchy.push_str(&instruction.name());
      call_hierarchy.push_str("#$");
    } else if instruction.opcode() == HloOpcode::Call {
      call_hierarchy.push_str(prefix);
      call_hierarchy.push_str(&instruction.name());
    }

    // Default case: create a new tree with leaves pointing to this instruction.
    let mut original_value_vec = vec![];
    original_value_vec.clone_from(instruction.shape().dimensions_vec());
    let mut original_value = OriginalValue::nw_from_tree(
      TupleTree::new_from_leaf_value(Some(OriginalArray::new(String::new(),
      original_value_vec))),
      Some(call_hierarchy));
    let mut has_original_value = false;
    for (shape_index, original_array)
      in original_value.mutable_original_arrays()
    {
      if ShapeUtil::get_subshape(instruction.shape(), shape_index).is_token() {
        continue;
      }
      let mut name = prefix.clone();
      name.push_str(&instruction.name());
      let mut original_array_index = vec![];
      original_array_index.clone_from(shape_index);
      *original_array.as_mut().unwrap() =
        OriginalArray::new(name, original_array_index);
      has_original_value = true;
    }
    if has_original_value {
      return Some(original_value);
    } else {
      return None;
    }
  }

  pub fn tree(&self) -> &TupleTree<Option<OriginalArray>> {
    &self.tree
  }

  pub fn mutable_tree(&mut self) -> &mut TupleTree<Option<OriginalArray>> {
    &mut self.tree
  }

  // Returns a const iterator over the pairs of ShapeIndex and
  // std::optional<OriginalArray>.
  pub fn original_array(&self, index: &Vec<i64>) -> &Option<OriginalArray> {
    self.tree().element(index)
  }

  pub fn mutable_original_array(&mut self, index: &Vec<i64>) -> &mut Option<OriginalArray> {
    self.mutable_tree().mutable_element(index)
  }

  pub fn is_empty(&self) -> bool {
    for leave in self.tree.leaves() {
      if leave.1.is_some() { return true; }
    }
    false
  }

  // Returns a const iterator over the pairs of ShapeIndex and
  // std::optional<OriginalArray>.
  pub fn original_arrays(&self) -> Vec<&(Vec<i64>, Option<OriginalArray>)> {
    self.tree().leaves()
  }

  pub fn mutable_original_arrays(&mut self) -> Vec<&mut (Vec<i64>, Option<OriginalArray>)> {
    self.mutable_tree().mutable_leaves()
  }

  pub fn is_compatible_with(&self, shape: &Shape) -> bool {
    if self.is_synthetic_call() {
      return true;
    }
    self.tree().is_structurally_compatible(shape)
  }

  pub fn is_tuple(&self) -> bool {
    self.tree.is_tuple()
  }

  // Gets the call hierarchy string of the original call instructions
  // that this OriginalValue is associated with. Returns std::nullopt if this
  // OriginalValue is not associated with a call instruction or the call
  // hierarchy is lost (e.g., after complicated optimizations).
  pub fn call_hierarchy(&self) -> &Option<String> {
    &self.call_hierarchy
  }

  pub fn set_call_hierarchy(&mut self, call_hierarchy: Option<String>) {
    self.call_hierarchy = call_hierarchy;
  }

  fn clear_internal_node_values(&mut self) {
    if self.is_synthetic_call() {
      return;
    }
    let mut tree = self.mutable_tree().clone();
    let mut func =
      |index: &Vec<i64>, value: &mut Option<OriginalArray>|
    {
      if !self.mutable_tree().is_leaf(index) {
        *value = None;
      }
    };
    tree.for_each_mutable_element(&mut func);
    self.tree = tree;
  }
}

fn node_to_string(node: &Node<Option<OriginalArray>>) -> String {
  if node.is_leaf() {
    let leaf_val = node.value();
    if leaf_val.is_some() {
      let mut result = String::new();
      result.push_str("{");
      result.push_str(&leaf_val.as_ref().unwrap().to_string());
      result.push_str("}");
      return result;
    }
    return "{}".to_string();
  }
  if node.children().is_empty() {
    return "()".to_string();
  }
  let mut children_str = vec![];
  for child in node.children() {
    children_str.push(node_to_string(child))
  }
  let mut result = String::new();
  result.push_str("(");
  let mut count = 1;
  for child_str in &children_str {
    result.push_str(child_str);
    if count == children_str.len() { break; }
    result.push_str(", ");
    count += 1;
  }
  result.push_str(")");
  result
}

#[cfg(test)]
mod tests {
  use super::*;
  use common::tuple_tree::Node;

  #[test]
  fn test_to_string() {
    let array1 =
      OriginalArray::new("inst1".to_string(), vec![]);
    assert_eq!(array1.to_string(), "\"inst1\"".to_string());

    let array2 =
      OriginalArray::new("inst2".to_string(), vec![1, 2]);
    assert_eq!(array2.to_string(), "\"inst2\" {1,2}".to_string());
  }

  #[test]
  fn test_equality() {
    let array1 =
      OriginalArray::new("inst1".to_string(), vec![]);
    let array2 =
      OriginalArray::new("inst1".to_string(), vec![]);
    let array3 =
      OriginalArray::new("inst2".to_string(), vec![]);
    let array4 =
      OriginalArray::new("inst1".to_string(), vec![1]);
    let array5 =
      OriginalArray::new("inst1".to_string(), vec![1]);

    assert_eq!(array1, array2);
    assert_ne!(array1, array3);
    assert_ne!(array1, array4);
    assert_eq!(array4, array5);
  }

  #[test]
  fn test_to_string_scalar() {
    let value = OriginalValue::new_from_root(
      &mut Node::leaf(
        Some(OriginalArray::new("inst1".to_string(),
      vec![]))),
      None);
    
    assert_eq!(value.to_string(), "{\"inst1\"}");
  }

  #[test]
  fn test_to_string_tuple() {
    let value = OriginalValue::new_from_root(
      &mut Node::tuple_children(vec![
        Node::leaf(Some(OriginalArray::new("inst1".to_string(), vec![1]))),
        Node::leaf(Some(OriginalArray::new("inst2".to_string(), vec![2]))),
        Node::tuple_children(vec![
          Node::leaf(Some(OriginalArray::new("inst3".to_string(), vec![3]))),
          Node::leaf(None)
        ])
      ]), None);
    
    assert_eq!(value.to_string(),
      "({\"inst1\" {1}}, {\"inst2\" {2}}, ({\"inst3\" {3}}, {}))".to_string());
  }

  #[test]
  fn test_to_string_synthetic() {
    let value = OriginalValue::new_from_root(
      &mut Node::tuple_default(), Some("".to_string()));
    assert_eq!(value.to_string(), "(),[\"\"]".to_string());
  }

  #[test]
  fn test_to_string_with_call_hierarchy() {
    let value = OriginalValue::new_from_root(
      &mut Node::leaf(Some(OriginalArray::new(
        "call_result".to_string(), vec![]))),
      Some("call_result#$".to_string()));
    assert_eq!(value.to_string(), "{\"call_result\"},[\"call_result#$\"]".to_string());
  }

  #[test]
  fn test_to_string_tuple_with_call_hierarchy() {
    let value = OriginalValue::new_from_root(
      &mut Node::tuple_children(vec![
        Node::leaf(Some(OriginalArray::new("inst1".to_string(), vec![]))),
        Node::leaf(Some(OriginalArray::new("inst2".to_string(), vec![]))),
      ]), Some("w1#$".to_string()));
    assert_eq!(value.to_string(), "({\"inst1\"}, {\"inst2\"}),[\"w1#$\"]".to_string());
  }

  #[test]
  fn test_element_access() {
    let mut value = OriginalValue::new_from_root(
      &mut Node::tuple_children(vec![
        Node::leaf(Some(OriginalArray::new("inst1".to_string(), vec![1]))),
        Node::leaf(Some(OriginalArray::new("inst2".to_string(), vec![2]))),
      ]), None);

    assert_eq!(value.original_array(&vec![0]),
      &Some(OriginalArray::new("inst1".to_string(), vec![1])));
    assert_eq!(value.original_array(&vec![1]),
      &Some(OriginalArray::new("inst2".to_string(), vec![2])));

    *value.mutable_original_array(&vec![1]) =
      Some(OriginalArray::new("inst3".to_string(), vec![3]));
    assert_eq!(value.original_array(&vec![1]),
      &Some(OriginalArray::new("inst3".to_string(), vec![3])));
  }

  #[test]
  fn test_elements() {
    let mut value = OriginalValue::new_from_root(
      &mut Node::tuple_children(vec![
        Node::leaf(Some(OriginalArray::new("inst1".to_string(), vec![1]))),
        Node::tuple_children(vec![
          Node::leaf(Some(OriginalArray::new("inst2".to_string(), vec![2])))]),
        Node::leaf(Some(OriginalArray::new("inst3".to_string(), vec![3]))),
      ]), None);

    let mut elements = vec![];
    for element in value.mutable_original_arrays() {
      elements.push(element);
    }

    assert_eq!(elements.len(), 3);
    assert_eq!(elements[0].0, vec![0]);
    assert_eq!(elements[0].1, Some(OriginalArray::new("inst1".to_string(), vec![1])));
    assert_eq!(elements[1].0, vec![1, 0]);
    assert_eq!(elements[1].1, Some(OriginalArray::new("inst2".to_string(), vec![2])));
    assert_eq!(elements[2].0, vec![2]);
    assert_eq!(elements[2].1, Some(OriginalArray::new("inst3".to_string(), vec![3])));
  }

  #[test]
  fn test_create_from_instruction() {
    let _hlo_string = "
    HloModule test

    ENTRY main {
      p0 = f32[] parameter(0)
      p1 = f32[] parameter{1)
      tuple = (f32[], f32[]) tuple(p0, p1)
      ROOT gte = f32[] get-tuple-element(tuple), index=1
    }
    ".to_string();
    //let module =
  }
}