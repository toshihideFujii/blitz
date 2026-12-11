use std::{fmt::Debug, hash::Hash};
use crate::array::Array;

// Simple 3D array structure.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Array3D<T> {
  array: Array<T>
}

impl<T> Array3D<T>
  where  T: Debug + Default + Clone + PartialEq + Eq + Hash + ToString
{
  pub fn default() -> Self {
    Array3D { array: Array::new(&vec![0, 0, 0]) }
  }

  // Creates an array of dimensions n1 x n2 x n3, uninitialized values.
  pub fn new(n1: i64, n2: i64, n3: i64) -> Self {
    Array3D { array: Array::new(&vec![n1, n2, n3]) }
  }

  // Creates an array of dimensions n1 x n2 x n3, initialized to value.
  pub fn new_with_value(n1: i64, n2: i64, n3: i64, value: T) -> Self {
    Array3D { array: Array::new_with_value(&vec![n1, n2, n3], value) }
  }

  // Creates an array from the given nested initializer list. The outer
  // initializer list is the first dimension, and so on.
  //
  // For example {{{1, 2}, {3, 4}, {5, 6}, {7, 8}},
  //              {{9, 10}, {11, 12}, {13, 14}, {15, 16}},
  //              {{17, 18}, {19, 20}, {21, 22}, {23, 24}}}
  // results in an array with n1=3, n2=4, n3=2.
  pub fn new_from(values: &Vec<Vec<Vec<T>>>) -> Self {
    Array3D { array: Array::new_3d(values) }
  }

  pub fn n1(&self) -> i64 {
    self.array.dim(0)
  }

  pub fn n2(&self) -> i64 {
    self.array.dim(1)
  }

  pub fn n3(&self) -> i64 {
    self.array.dim(2)
  }

  // Returns a vector containing the dimensions of the array.
  pub fn dimensions(&self) -> &Vec<i64> {
    unimplemented!()
  }

  pub fn num_dimensions(&self) -> usize {
    unimplemented!()
  }

  pub fn dim(&self, _dim: usize) -> usize {
    unimplemented!()
  }

  pub fn num_elements(&self) -> usize {
    self.array.num_elements()
  }

  pub fn fill(&mut self, value: T) {
    self.array.fill(value);
  }

  pub fn at(&self, n1: i64, n2: i64, n3: i64) -> &T {
    self.array.at(&vec![n1, n2, n3])
  }

  pub fn mutable_at(&mut self, n1: i64, n2: i64, n3: i64) -> &mut T {
    self.array.mutable_at(&vec![n1, n2, n3])
  }

  // Invokes a callback with the (indices, value) for each cell in the array.
  pub fn each<F>(&self, _f: &mut F)
    where F: FnMut(&Vec<i64>, &T)
  {
    unimplemented!()
  }
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn test_uninitialized_dims_ctor() {
    let uninit: Array3D<i64> = Array3D::new(2, 3, 4);
    assert_eq!(uninit.n1(), 2);
    assert_eq!(uninit.n2(), 3);
    assert_eq!(uninit.n3(), 4);
    assert_eq!(uninit.num_elements(), 24);
  }

  #[test]
  fn test_fill_ctor() {
    let full_of_7 =
      Array3D::new_with_value(2, 3, 4, 7);
    assert_eq!(full_of_7.n1(), 2);
    assert_eq!(full_of_7.n2(), 3);
    assert_eq!(full_of_7.n3(), 4);

    for n1 in 0..full_of_7.n1() {
      for n2 in 0..full_of_7.n2() {
        for n3 in 0..full_of_7.n3() {
          assert_eq!(full_of_7.at(n1, n2, n3), &7);
        }
      }
    }
  }

  #[test]
  fn test_initializer_list_ctor() {
    let values = vec![
      vec![vec![1, 2], vec![3, 4], vec![5, 6], vec![7, 8]],
      vec![vec![9, 10], vec![11, 12], vec![13, 14], vec![15, 16]], 
      vec![vec![17, 18], vec![19, 20], vec![21, 22], vec![23, 24]], 
    ];
    let arr = Array3D::new_from(&values);
    assert_eq!(arr.n1(), 3);
    assert_eq!(arr.n2(), 4);
    assert_eq!(arr.n3(), 2);
    assert_eq!(arr.num_elements(), 24);

    assert_eq!(arr.at(0, 0, 0), &1);
    assert_eq!(arr.at(0, 0, 1), &2);
    assert_eq!(arr.at(0, 1, 0), &3);
    assert_eq!(arr.at(0, 3, 1), &8);
    assert_eq!(arr.at(1, 0, 0), &9);
    assert_eq!(arr.at(1, 1, 1), &12);
    assert_eq!(arr.at(2, 0, 0), &17);
    assert_eq!(arr.at(2, 1, 1), &20);
    assert_eq!(arr.at(2, 2, 0), &21);
    assert_eq!(arr.at(2, 3, 1), &24);
  }

  #[test]
  fn test_initializer_list_ctor_f64() {
    /*
    let values = vec![
      vec![vec![1.0, 2.0], vec![3.0, 4.0], vec![5.0, 6.0], vec![7.0, 8.0]],
      vec![vec![9.0, 10.0], vec![11.0, 12.0], vec![13.0, 14.0], vec![15.0, 16.0]], 
      vec![vec![17.0, 18.0], vec![19.0, 20.0], vec![21.0, 22.0], vec![23.0, 24.0]], 
    ];
    let arr = Array3D::new_from(values);
    assert_eq!(arr.n1(), 3);
    assert_eq!(arr.n2(), 4);
    assert_eq!(arr.n3(), 2);
    assert_eq!(arr.num_elements(), 24);

    assert_eq!(arr.data(0, 0, 0), &1.0);
    assert_eq!(arr.data(0, 0, 1), &2.0);
    assert_eq!(arr.data(0, 1, 0), &3.0);
    assert_eq!(arr.data(0, 3, 1), &8.0);
    assert_eq!(arr.data(1, 0, 0), &9.0);
    assert_eq!(arr.data(1, 1, 1), &12.0);
    assert_eq!(arr.data(2, 0, 0), &17.0);
    assert_eq!(arr.data(2, 1, 1), &20.0);
    assert_eq!(arr.data(2, 2, 0), &21.0);
    assert_eq!(arr.data(2, 3, 1), &24.0);
    */
  }

  #[test]
  fn test_fill() {
    let mut full_of_7 =
      Array3D::new_with_value(2, 3, 4, 7);
    for n1 in 0..full_of_7.n1() {
      for n2 in 0..full_of_7.n2() {
        for n3 in 0..full_of_7.n3() {
          assert_eq!(full_of_7.at(n1, n2, n3), &7);
        }
      }
    }
    full_of_7.fill(11);
    for n1 in 0..full_of_7.n1() {
      for n2 in 0..full_of_7.n2() {
        for n3 in 0..full_of_7.n3() {
          assert_eq!(full_of_7.at(n1, n2, n3), &11);
        }
      }
    }
  }
}