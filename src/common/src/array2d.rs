use std::{fmt::Debug, hash::Hash};
use crate::{array::Array, util::log_2_ceiling};

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Array2D<T> {
  array: Array<T>
}

impl<T> Array2D<T>
  where T: Debug + Default + Clone + PartialEq + Eq + Hash + ToString
{
  pub fn default() -> Self {
    Array2D { array: Array::new(&vec![0, 0]) }
  }

  pub fn new(n1: i64, n2: i64) -> Self {
    Array2D { array: Array::new(&vec![n1, n2]) }
  }

  pub fn new_with_value(n1: i64, n2: i64, value: T) -> Self {
    Array2D { array: Array::new_with_value(&vec![n1, n2], value) }
  }

  pub fn new_from(values: &Vec<Vec<T>>) -> Self {
    Array2D { array: Array::new_2d(values) }
  }

  pub fn n1(&self) -> i64 {
    self.array.dim(0)
  }

  pub fn n2(&self) -> i64 {
    self.array.dim(1)
  }

  pub fn height(&self) -> i64 {
    self.array.dim(0)
  }

  pub fn width(&self) -> i64 {
    self.array.dim(1)
  }

  pub fn num_elements(&self) -> usize {
    self.array.num_elements()
  }

  pub fn dimensions(&self) -> &Vec<i64> {
    self.array.dimensions()
  }

  pub fn transpose_dimensions(&mut self, permutation: &Vec<i64>) {
    self.array.transpose_dimensions(permutation);
  }

  pub fn at(&self, n1: i64, n2: i64) -> &T {
    self.array.at(&vec![n1, n2])
  }

  pub fn mutable_at(&mut self, n1: i64, n2: i64) -> &mut T {
    self.array.mutable_at(&vec![n1, n2])
  }

  // Fills the array with the specified value.
  pub fn fill(&mut self, value: T) {
    self.array.fill(value);
  }
  
  // Fills the array with a pattern of values of the form:
  //    (rowno << log2ceil(width) | colno) + start_value
  // This makes it easy to see distinct row/column values in the array.
  pub fn fill_unique(&mut self, _start_value: T) {
    let _shift = log_2_ceiling(self.n2() as usize) as usize;
    for _i0 in 0..self.n1() {
      for _i1 in 0..self.n2() {
        //self.array.mutable_at(&vec![i0, i1])
          //= ((i0 << shift) | i1) + start_value;
      }
    }
  }

  pub fn values(&self) -> &Vec<T> {
    self.array.values()
  }

  pub fn reshape(&mut self, new_dimensions: &Vec<i64>) {
    self.array.reshape(new_dimensions);
  }

  // Applies f to all cells in this array, in row-major order.
  pub fn each(&self, f: &dyn Fn(i64, i64, &T)) {
    for i0 in 0..self.n1() {
      for i1 in 0..self.n2() {
        f(i0, i1, self.array.at(&vec![i0, i1]));
      }
    }
  } 

  pub fn data(&self, _n1: usize, _n2: usize) -> &T {
    unimplemented!()
  }

  pub fn set_data(&mut self, _n1: usize, _n2: usize, _data: T) {
    unimplemented!()
  }
}

// Returns a linspace-populated Array2D in the range [from, to] (inclusive)
// with dimensions n1 x n2.
pub fn make_linspace_array2d(
  _from: f64, _to: f64, _n1: i64, _n2: i64) -> Array2D<f64>
{
  /*
  let mut array = Array2D::new(n1, n2);
  let count = n1 * n2;
  let mut step: f64 = 0.0;
  if count > 1 { step = (to - from) / (count - 1) as f64; }

  let mut set = |index: usize, value: f64| {
    array.set_data(index / n2, index % n2, value);
  };

  for i in 0..count - 1 {
    set(i, from + (i as f64) * step);
  }
  set(count - 1, to);
  array
  */
  unimplemented!()
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn test_default_ctor() {
    let empty: Array2D<i64> = Array2D::default();
    assert_eq!(empty.n1(), 0);
    assert_eq!(empty.n2(), 0);
    assert_eq!(empty.num_elements(), 0);
  }

  #[test]
  fn test_uninitialized_dims_ctor() {
    let uninit: Array2D<i64> = Array2D::new(2, 3);
    assert_eq!(uninit.n1(), 2);
    assert_eq!(uninit.n2(), 3);
    assert_eq!(uninit.num_elements(), 6);
  }

  #[test]
  fn test_fill_ctor() {
    let full_of_7 =
      Array2D::new_with_value(2, 3, 7);
    assert_eq!(full_of_7.n1(), 2);
    assert_eq!(full_of_7.n2(), 3);
    for n1 in 0..full_of_7.n1() {
      for n2 in 0..full_of_7.n2() {
        assert_eq!(full_of_7.at(n1, n2), &7);
      }
    }
  }

  #[test]
  fn test_initializer_list_ctor() {
    let values = vec![vec![1, 2, 3], vec![4, 5, 6]];
    let arr = Array2D::new_from(&values);

    assert_eq!(arr.n1(), 2);
    assert_eq!(arr.n2(), 3);

    assert_eq!(arr.at(0, 0), &1);
    assert_eq!(arr.at(0, 1), &2);
    assert_eq!(arr.at(0, 2), &3);
    assert_eq!(arr.at(1, 0), &4);
    assert_eq!(arr.at(1, 1), &5);
    assert_eq!(arr.at(1, 2), &6);
  }

  #[test]
  fn test_initializer_list_ctor_f64() {
    /*
    let values = vec![vec![1.0, 2.0, 3.0], vec![4.0, 5.0, 6.0]];
    let arr = Array2D::new_from(&values);

    assert_eq!(arr.n1(), 2);
    assert_eq!(arr.n2(), 3);

    assert_eq!(arr.values[0][0], 1.0);
    assert_eq!(arr.values[0][1], 2.0);
    assert_eq!(arr.values[0][2], 3.0);
    assert_eq!(arr.values[1][0], 4.0);
    assert_eq!(arr.values[1][1], 5.0);
    assert_eq!(arr.values[1][2], 6.0);
    */
  }

  #[test]
  fn test_accessors() {
    let values = vec![vec![1, 2, 3], vec![4, 5, 6]];
    let arr = Array2D::new_from(&values);

    assert_eq!(arr.n1(), 2);
    assert_eq!(arr.n2(), 3);
    assert_eq!(arr.height(), 2);
    assert_eq!(arr.width(), 3);
    assert_eq!(arr.num_elements(), 6);
  }

  #[test]
  fn test_indexing_read_write() {
    let values = vec![vec![1, 2, 3], vec![4, 5, 6]];
    let mut arr = Array2D::new_from(&values);

    assert_eq!(arr.at(1, 1), &5);
    assert_eq!(arr.at(1, 2), &6);
    *arr.mutable_at(1, 1) = 51;
    *arr.mutable_at(1, 2) = 61;
    assert_eq!(arr.at(1, 1), &51);
    assert_eq!(arr.at(1, 2), &61);
  }

  #[test]
  fn test_indexing_read_write_bool() {
    let values =
      vec![vec![false, true, false], vec![true, true, false]];
    let mut arr = Array2D::new_from(&values);

    assert_eq!(arr.at(1, 1), &true);
    assert_eq!(arr.at(1, 2), &false);
    *arr.mutable_at(1, 1) = false;
    *arr.mutable_at(1, 2) = true;
    assert_eq!(arr.at(1, 1), &false);
    assert_eq!(arr.at(1, 2), &true);
  }

  #[test]
  fn test_fill() {
    let mut full_of_7 =
      Array2D::new_with_value(2, 3, 7);
    for n1 in 0..full_of_7.n1() {
      for n2 in 0..full_of_7.n2() {
        assert_eq!(full_of_7.at(n1, n2), &7);
      }
    }

    full_of_7.fill(11);
    for n1 in 0..full_of_7.n1() {
      for n2 in 0..full_of_7.n2() {
        assert_eq!(full_of_7.at(n1, n2), &11);
      }
    }
  }

  #[test]
  fn test_linspace() {
    /*
    let arr = make_linspace_array2d(1.0, 3.5, 3, 2);
    assert_eq!(arr.n1(), 3);
    assert_eq!(arr.n2(), 2);

    assert_eq!(arr.data(0, 0), &1.0);
    assert_eq!(arr.data(0, 1), &1.5);
    assert_eq!(arr.data(1, 0), &2.0);
    assert_eq!(arr.data(1, 1), &2.5);
    assert_eq!(arr.data(2, 0), &3.0);
    assert_eq!(arr.data(2, 1), &3.5);
    */
  }

  #[test]
  fn test_stringification() {
    unimplemented!()
  }

  #[test]
  fn test_equals() {
    let arr0 = Array2D::new_from(
      &vec![vec![1, 2], vec![3, 4], vec![5, 6]]);
    let arr1 = Array2D::new_from(
      &vec![vec![1, 2], vec![3, 4], vec![5, 6]]);
    assert_eq!(arr0 == arr1, true);
    assert_eq!(arr0 != arr1, false);
    assert_eq!(arr1 == arr0, true);
    assert_eq!(arr1 != arr0, false);

    let arr2 = Array2D::new_from(
      &vec![vec![1, 2], vec![3, 4], vec![5, 6], vec![7, 8]]);
    assert_eq!(arr0 != arr2, true);
    assert_eq!(arr0 == arr2, false);

    let arr3 = Array2D::new_from(
      &vec![vec![1, 2, 3], vec![4, 5, 6]]);
    assert_eq!(arr0 != arr3, true);
    assert_eq!(arr0 == arr3, false);

    let arr4 = Array2D::new_from(
      &vec![vec![1, 2], vec![3, 4]]);
    assert_eq!(arr0 != arr4, true);
    assert_eq!(arr0 == arr4, false);

    let arr5 = Array2D::new_from(
      &vec![vec![1, 2], vec![13, 4], vec![5, 6]]);
    assert_eq!(arr0 != arr5, true);
    assert_eq!(arr0 == arr5, false);

    let bool_arr0 = Array2D::new_from(
      &vec![vec![false], vec![true]]);
    let bool_arr1 = Array2D::new_from(
      &vec![vec![false], vec![true]]);
    assert_eq!(bool_arr0 == bool_arr1, true);
    assert_eq!(bool_arr0 != bool_arr1, false);

    let bool_arr2 = Array2D::new_from(
    &vec![vec![false], vec![false]]);
    assert_eq!(bool_arr0 == bool_arr2, false);
    assert_eq!(bool_arr0 != bool_arr2, true);
  }
}