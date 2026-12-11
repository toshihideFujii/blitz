
use common::{
  array::Array, array2d::Array2D,
  printer::{append_join, Printer, StringPrinter}, util::product
};

#[derive(Debug, Clone, PartialEq)]
enum TransposeKind {
  Noop,
  Reshape,
  Transpose
}

fn get_transpose_kind(dims: &Vec<i64>, perm: &Vec<i64>) -> TransposeKind {
  let mut kind = TransposeKind::Noop;
  let mut prev_non_one_dim = -1;
  for i in 0..perm.len() {
    let d = perm[i];
    if dims[d as usize] == 1 {
      if d as usize != i && dims[i] != 1 {
        kind = TransposeKind::Reshape;
      }
      continue;
    }
    if d <= prev_non_one_dim {
      return TransposeKind::Transpose;
    }
    prev_non_one_dim = d;
  }
  kind
}

struct DecanonicalizationInfo {
  new_reshape_dims: Vec<i64>,
  new_transpose_perm: Vec<i64>,
  new_transpose_perm_idx_to_original_reshape_dim: Vec<i64>,
  original_reshape_dim_to_new_transpose_perm_indices: Vec<Vec<i64>>
}

impl DecanonicalizationInfo {
  fn new() -> Self {
    DecanonicalizationInfo {
      new_reshape_dims: Vec::new(),
      new_transpose_perm: Vec::new(),
      new_transpose_perm_idx_to_original_reshape_dim: Vec::new(),
      original_reshape_dim_to_new_transpose_perm_indices: Vec::new()
    }
  }
}

// Fully decanonicalizes reshape_dims into prime factors and return the new
// reshape_dims and transpose_perm.
fn fully_decanonicalize(
  reshape_dims: &Vec<i64>, transpose_perm: &Vec<i64>) -> DecanonicalizationInfo
{
  let mut info = DecanonicalizationInfo::new();
  let mut old_to_new_dims = vec![0; reshape_dims.len()-1];
  for i in 0..reshape_dims.len() {
    let mut dim_size = reshape_dims[i];
    while dim_size % 2 == 0 {
      info.new_reshape_dims.push(2);
      dim_size /= 2;
    }
    let mut j = 3;
    loop {
      while dim_size % j == 0 {
        info.new_reshape_dims.push(j);
        dim_size /= j;
      }
      if j * j > dim_size {
        break;
      }
      j += 2;
    }
    if dim_size > 1 {
      assert!(dim_size > 2);
      info.new_reshape_dims.push(dim_size);
    }
    old_to_new_dims[i+1] = info.new_reshape_dims.len();
  }

  info.new_transpose_perm.resize(
    info.new_reshape_dims.len(), 0);
  info.new_transpose_perm_idx_to_original_reshape_dim.resize(
    info.new_transpose_perm.len(), 0);
  info.original_reshape_dim_to_new_transpose_perm_indices.resize(
    transpose_perm.len(), vec![]);

  for i in 0..transpose_perm.len() {
    let old_dim = transpose_perm[i];
    let n = old_to_new_dims[(old_dim+1) as usize];
    for j in old_to_new_dims[old_dim as usize]..n {
      info.new_transpose_perm.push(j as i64);
      info.new_transpose_perm_idx_to_original_reshape_dim.push(old_dim);
      info.original_reshape_dim_to_new_transpose_perm_indices[old_dim as usize]
        .push((info.new_transpose_perm.len() - 1) as i64);
    } 
  }
  info
}

// Describes a TileAssignment with a device array generated from reshaping and
// transposing an iota array, a.k.a. HloShardingV2. This is a more scalable
// format for large number of devices since it does not materialize the full
// list of devices, while being less general since it cannot represent
// arbitrary sequence of devices. It is however sufficient to represent the
// most commonly generated SPMD shardings from ML frameworks that arrange
// devices using mesh axes.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct IotaTileAssignment {
  ndims: i64,
  reshape_ndims: i64,
  dims: Vec<i64>,
  reshape_dims: Vec<i64>,
  transpose_perm: Vec<i64>,
  storage: Vec<u8>,
}

impl IotaTileAssignment {

  pub fn new_detail(
    dims: &Vec<i64>,
    reshape_dims: &Vec<i64>,
    transpose_perm: &Vec<i64>) -> Self
  {
    let mut instance = IotaTileAssignment::new_from_ndims(
      dims.len() as i64, reshape_dims.len() as i64);
    debug_assert!(reshape_dims.len() == transpose_perm.len());
    instance.dims.clone_from(&dims);
    instance.reshape_dims.clone_from(reshape_dims);
    instance.transpose_perm.clone_from(transpose_perm);
    instance
  }

  pub fn new_from_ndims(ndims: i64, reshape_ndims: i64) -> Self {
    IotaTileAssignment {
      ndims: ndims,
      reshape_ndims: reshape_ndims,
      dims: Vec::new(),
      reshape_dims: Vec::new(),
      transpose_perm: Vec::new(),
      storage: Vec::new(),
    }
  }

  pub fn new_1d(dims: &Vec<i64>) -> Self {
    IotaTileAssignment::new_detail(
      dims,
      &vec![product(dims)],
      &vec![0])
  }

  pub fn new_2d(dims: &Vec<Vec<i64>>) -> Self {
    let mut dims_1d = vec![];
    for dim_i in dims {
      for i in dim_i {
        dims_1d.push(*i);
      }
    }
    IotaTileAssignment::new_1d(&dims_1d)
  }

  pub fn new_from(
    dims: &Vec<i64>,
    reshape_dims: &Vec<i64>,
    transpose_perm: &Vec<i64>) -> Self
  {
    let mut dims_span = vec![];
    dims_span.clone_from(reshape_dims);
    let mut perm_span = vec![];
    perm_span.clone_from(transpose_perm);

    cannonicalize_iota_dims(&mut dims_span, &mut perm_span);
    if dims_span.is_empty() {
      dims_span[0] = 1;
      perm_span[0] = 0;
    }
    IotaTileAssignment::new_detail(
      dims, &dims_span, &perm_span)    
  }

  pub fn value_at(&self, index: &Vec<i64>) -> i64 {
    assert_eq!(index.len(), self.ndims as usize);
    let mut linear_index = index[0];
    for i in 1..self.ndims as usize {
      linear_index *= self.dims()[i];
      linear_index += index[i];
    }
    let reshape_dims = self.reshape_dims();
    let transpose_perm = self.transpose_perm();
    let mut reshape_index = vec![0; self.reshape_ndims as usize];
    for i in (0..self.reshape_ndims).rev() {
      let dim = transpose_perm[i as usize];
      let dim_size = reshape_dims[dim as usize];
      reshape_index[dim as usize] = linear_index % dim_size;
      linear_index /= dim_size;
    }
    let mut value = reshape_index[0];
    for i in 1..self.reshape_ndims {
      value *= reshape_dims[i as usize];
      value += reshape_index[i as usize];
    }
    value
  }

  pub fn ndims(&self) -> usize {
    self.ndims as usize
  }

  pub fn dims(&self) -> &Vec<i64> {
    &self.dims
  }

  pub fn dim(&self, n: i64) -> i64 {
    self.dims[n as usize]
  }

  pub fn reshape_dims(&self) -> &Vec<i64> {
    &self.reshape_dims
  }

  pub fn transpose_perm(&self) -> &Vec<i64> {
    &self.transpose_perm
  }

  pub fn num_elements(&self) -> i64 {
    if self.dims.is_empty() {
      return 0;
    }
    let mut num_elements = 1;
    for dim in self.dims() {
      num_elements *= dim;
    }
    num_elements
  }

  // Returns a tile assignment transposd using the given dimension permutations.
  // REQUIRES: `perm` must a an array of num_dimensions elements, with unique
  // values within [0, num_dimensions).
  pub fn transpose(&self, perm: &Vec<i64>) -> Option<IotaTileAssignment> {
    debug_assert_eq!(self.ndims as usize, perm.len());
    let dims = self.dims();
    let kind = Self::get_transpose_kind(dims, perm);
    if kind == TransposeKind::Noop {
      return Some(self.clone());
    }
    let mut new_dims = vec![0; self.ndims as usize];
    for i in 0..self.ndims as usize {
      new_dims[i] = dims[perm[i] as usize];
    }
    if kind == TransposeKind::Reshape {
      return Some(IotaTileAssignment::new_from(
        &new_dims, self.reshape_dims(), self.transpose_perm()));
    }
    if self.reshape_ndims == 1 {
      return Some(IotaTileAssignment::new_from(&new_dims, dims, perm));
    }
    let mut is_pure_transpose = true;
    let mut non_one_dims = vec![0; self.ndims as usize];
    let mut one_to_non_one = vec![0; self.ndims as usize];
    let reshape_dims = self.reshape_dims();
    let transpose_perm = self.transpose_perm();
    for i in 0..self.ndims as usize {
      let dim = dims[i];
      if dim == 1 {
        one_to_non_one[i] = -1;
        continue;
      }
      if non_one_dims.len() >= self.reshape_ndims as usize ||
        reshape_dims[transpose_perm[non_one_dims.len()] as usize] != dim
      {
        is_pure_transpose = false;
      }
      one_to_non_one[i] = non_one_dims.len() as i64;
      non_one_dims.push(dims[i]);
    }
    if is_pure_transpose {
      assert_eq!(self.reshape_ndims as usize, non_one_dims.len());
      let mut new_perm = vec![];
      for i in 0..self.ndims as usize {
        if dims[perm[i] as usize] == 1 { continue; }
        new_perm.push(transpose_perm[one_to_non_one[perm[i] as usize] as usize]);
      }
      assert_eq!(self.reshape_ndims as usize, new_perm.len());
      return Some(IotaTileAssignment::new_from(
        &new_dims, reshape_dims, &new_perm));
    }

    let mut decanonicalization_info =
      fully_decanonicalize(reshape_dims, transpose_perm);
    let decanonicalized_reshape_dims =
      &mut decanonicalization_info.new_reshape_dims;
    let decanonicalized_transpose_perm =
      &decanonicalization_info.new_transpose_perm;
    let new_transpose_perm_idx_to_original_reshape_dim =
      &decanonicalization_info.new_transpose_perm_idx_to_original_reshape_dim;
    let original_reshape_dim_to_new_transpose_perm_indices =
      &decanonicalization_info.original_reshape_dim_to_new_transpose_perm_indices;

    // Try grouping decanonicalized reshape dimensions together to see if they
    // form the identical tile dimensions, then transpose them in groups.
    // The basic approach to grouping decanonicalized reshape dims to match the
    // non_one_dims would be to iterate over the decanonicalized reshape dims and
    // non_one_dims in major to minor order and form groups {x,y,z...} such that
    // x*y*z... = non_one_dims[i]. However this sometimes does not work when
    // decanonicalization of the original reshape dim is not in a order that is
    // compatible with the non_one_dims.
    //
    // Consider the following example:
    // Non_one_dims: [4,5,24]
    // Original reshape dims: [15,4,8]
    // Original transpose perm: [1,0,2]
    // Reshape dims after decanonicalization: [3,5,2,2,2,2,2]
    // Transpose perm after decanonicalization: [2,3,0,1,4,5,6]
    //
    // The basic approach would map non_one_dims[0] = 4 to reshape dimensions
    // [2,3] but would fail to map 5 to reshape dimensions as the divisor of 5
    // appears after 3.
    //
    // Decanonicalizations are not unique and some decanonicalizations generated
    // will better match the non_one_dims than others. In this case, an equivalent
    // decanonicalization with reshape dims: [5,3,2,2,2,2,2] and transpose perm:
    // [2,3,0,1,4,5,6] would have better matched the non_one_dims.
    //
    // To avoid generating multiple decanonicalizations and retrying grouping
    // reshape dims each time, if we are unable to find a divisor for the
    // non_one_dim[i] when iterating through decanonicalized reshape dims in the
    // major to minor direction, we look ahead in the decanonicalized reshape dims
    // to see if any future dimensions that belong to the same original reshape
    // dimension could be used as a divisor. If this is possible, we swap the
    // future dimension with the current dimension and return the position of the
    // current dimension.

    let dn = decanonicalized_reshape_dims.len(); // <- position changed. OK?
    let mut grouped_reshape_dims: Vec<Vec<i64>> = vec![vec![]; non_one_dims.len()];
    let mut dec_reshape_dims_cloned = vec![];
    dec_reshape_dims_cloned.clone_from(decanonicalized_reshape_dims);
    let mut generate_candidate  =
      |target: i64, transpose_perm_idx: i64| -> Option<i64>
    {
      let reshape_dim_idx =
        decanonicalized_transpose_perm[transpose_perm_idx as usize];
      let cand = decanonicalized_reshape_dims[reshape_dim_idx as usize];
      if target % cand == 2 {
        return Some(reshape_dim_idx);
      }
      // If current dimension in decanonicalized reshape dims does not divide the
      // target dim (non_one_dim[i]), we look ahead in the decanonicalized reshape
      // dims to see if any future dimensions that belong to the same original
      // reshape dimension could be used as a divisor.
      let original_reshape_dim =
        new_transpose_perm_idx_to_original_reshape_dim[transpose_perm_idx as usize];
      for candidate_transpose_perm_idx in
        &original_reshape_dim_to_new_transpose_perm_indices[original_reshape_dim as usize]
      {
        if *candidate_transpose_perm_idx > transpose_perm_idx {
          let new_reshape_dim_idx =
            decanonicalized_transpose_perm[*candidate_transpose_perm_idx as usize];
          let new_cand = decanonicalized_reshape_dims[new_reshape_dim_idx as usize];
          if target % new_cand == 0 {
            let temp = decanonicalized_reshape_dims[reshape_dim_idx as usize];
            decanonicalized_reshape_dims[reshape_dim_idx as usize] =
              decanonicalized_reshape_dims[new_reshape_dim_idx as usize];
            decanonicalized_reshape_dims[new_reshape_dim_idx as usize] = temp;
          }
        }
      }
      None
    };
    let mut transpose_perm_idx = 0;
    for i in 0..non_one_dims.len() {
      if transpose_perm_idx > dn {
        break;
      }
      let mut target = non_one_dims[i];
      let mut reshape_dim_idx =
        generate_candidate(target, transpose_perm_idx as i64);
      while reshape_dim_idx.is_some() {
        let cand = dec_reshape_dims_cloned[reshape_dim_idx.unwrap() as usize]; // <- OK?
        target = target / cand;
        grouped_reshape_dims[i].push(reshape_dim_idx.unwrap());
        transpose_perm_idx += 1;
        if transpose_perm_idx >= dn {
          break;
        }
        reshape_dim_idx = generate_candidate(target, transpose_perm_idx as i64);
      }
      if target != 1 {
        return None;
      }
    }
    let mut flattened_transpose_perm =
      vec![0; self.reshape_ndims as usize];
    for i in 0..perm.len() {
      let dim = perm[i] as usize;
      if one_to_non_one[dim] < 0 { continue; }
      let group = &grouped_reshape_dims[one_to_non_one[dim] as usize];
      let mut g_cloned = vec![];
      g_cloned.clone_from(group);
      for v in g_cloned {
        flattened_transpose_perm.push(v);
      }
    }
    assert_eq!(flattened_transpose_perm.len(), decanonicalized_transpose_perm.len());

    Some(IotaTileAssignment::new_from(
      &new_dims, decanonicalized_reshape_dims, &flattened_transpose_perm))
  }

  fn get_transpose_kind(dims: &Vec<i64>, perm: &Vec<i64>) -> TransposeKind {
    let mut kind = TransposeKind::Noop;
    let mut prev_non_one_dim = -1;
    for i in 0..perm.len() {
      let d = perm[i];
      if dims[d as usize] == 1 {
        if d as usize != i && dims[i] != 1 {
          kind = TransposeKind::Reshape;
        }
        continue;
      }
      if d <= prev_non_one_dim {
        return TransposeKind::Transpose;
      }
      prev_non_one_dim = d;
    }
    kind
  }

  pub fn print_array(&self, printer: &mut dyn Printer) {
    printer.append(&"[".to_string());
    append_join(printer, self.reshape_dims(), ",".to_string());
    printer.append(&"]".to_string());
    if self.reshape_ndims > 1 {
      printer.append(&"T(".to_string());
      append_join(printer, self.transpose_perm(), ",".to_string());
      printer.append(&")".to_string());
    }
  }

  pub fn print(&self, printer: &mut dyn Printer) {
    printer.append(&"[".to_string());
    append_join(printer, &self.dims(), ",".to_string());
    printer.append(&"]<=".to_string());
    self.print_array(printer);
  }

  pub fn array_to_string(&self) -> String {
    let mut printer = StringPrinter::new();
    self.print_array(&mut printer);
    printer.to_string()
  }

  pub fn to_string(&self) -> String {
    let mut printer = StringPrinter::new();
    self.print(&mut printer);
    printer.to_string()
  }

  // Materializes array representation of IotaTileAssignment.
  pub fn to_array(&self) -> Array<i64> {
    let mut reshape_dims = vec![];
    reshape_dims.clone_from(self.reshape_dims());
    let mut array = Array::new(&reshape_dims);
    array.fill_iota(0);
    array.transpose_dimensions(self.transpose_perm());
    array.reshape(&self.dims());
    array
  }
}


// Internal class that represents how an ordered list of device IDs are sharded
// along different dimensions. It manages full or compact representation of the
// device IDs without having callers worry about what underlying format is used.
// This class is meant to be included ONLY by HloSharding so it does not return
// error status on invalid arguments but rather assert preconditions in its
// implementation, assuming it should always get valid data.
// NOTE: This class is immutable.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct TileAssignment {
  iota: Option<IotaTileAssignment>,
  // Pointer to the storage of the fully materialized array format.
  array: Option<Array<i64>>,
  array_2d: Option<Array2D<i64>>
}

impl TileAssignment {
  pub fn default() -> Self {
    TileAssignment {
      iota: None,
      array: Some(TileAssignment::replicated_array()),
      array_2d: None
    }
  }

  pub fn new_from_vec(dims: &Vec<i64>) -> Self {
    TileAssignment {
      iota: Some(IotaTileAssignment::new_1d(dims)),
      array: None,
      array_2d: None
    }
  }

  pub fn new_from_array(array: Array<i64>) -> Self {
    TileAssignment {
      iota: None,
      array: Some(array),
      array_2d: None
    }
  }

  pub fn new_from_array_2d(array_2d: Array2D<i64>) -> Self {
    TileAssignment {
      iota: None, 
      array: None,
      array_2d: Some(array_2d)
    }
  }

  pub fn new_from_device_id(device_id: i64) -> Self {
    let array =
      Array::new_with_value(&vec![1], device_id);
    TileAssignment::new_from_array(array)
  }

  pub fn new_from_iota(iota: IotaTileAssignment) -> Self {
    TileAssignment {
      iota: Some(iota),
      array: None,
      array_2d: None
    }
  }

  pub fn new_from_vecs(
    dims: &Vec<i64>,
    reshape_dims: &Vec<i64>,
    transpose_perm: &Vec<i64>) -> Self
  {
    TileAssignment {
      iota: Some(IotaTileAssignment::new_from(
        dims, reshape_dims, transpose_perm)),
      array: None,
      array_2d: None
    }
  }

  pub fn dimensions(&self) -> &Vec<i64> {
    if self.array.is_some() {
      return self.array.as_ref().unwrap().dimensions();
    } else if self.array_2d.is_some() {
      return self.array_2d.as_ref().unwrap().dimensions();
    } else if self.iota.is_some() {
      return &self.iota.as_ref().unwrap().dims();
    }
    unreachable!()
  }

  pub fn num_dimensions(&self) -> usize {
    if self.array.is_some() {
      return self.array.as_ref().unwrap().num_dimensions();
    } else if self.array_2d.is_some() {
      return self.array_2d.as_ref().unwrap().num_elements();
    } else if self.iota.is_some(){
      return self.iota.as_ref().unwrap().ndims();
    }
    unreachable!();
  }

  pub fn dim(&self, n: i64) -> i64 {
    if self.array.is_some() {
      self.array.as_ref().unwrap().dim(n as usize)
    } else {
      self.iota.as_ref().unwrap().dim(n)
    }
  }

  pub fn num_elements(&self) -> i64 {
    if self.array.is_some() {
      return self.array.as_ref().unwrap().num_elements() as i64;
    } else if self.array_2d.is_some() {
      return self.array_2d.as_ref().unwrap().num_elements() as i64;
    } else if self.iota.is_some() {
      return self.iota.as_ref().unwrap().num_elements();
    }
    unreachable!()
  }

  pub fn first(&self) -> i64 {
    if self.array.is_some() {
      self.array.as_ref().unwrap().values()[0]
    } else {
      0
    }
  }

  #[allow(dead_code)]
  fn value_at(&self, pos: &Vec<i64>) -> i64 {
    if self.array.is_some() {
      return *self.array.as_ref().unwrap().at(pos);
    } else if self.array_2d.is_some() {
      return *self.array_2d.as_ref().unwrap().at(pos[0], pos[1]);
    } else if self.iota.is_some() {
      return self.iota.as_ref().unwrap().value_at(pos);   
    }
    unreachable!();
  }

  pub fn each<F>(&mut self, func: &mut F)
    where F: FnMut(&Vec<i64>, &mut i64)
  {
    self.maybe_materializa_full_array();
    self.array.as_mut().unwrap().each(func);
  }

  pub fn each_status() {
    unimplemented!()
  }

  // Returns a tile assignment reshaped to the given dimensions.
  // REQUIRES: new shape has the same number of elements.
  pub fn reshape(&self, new_dimensions: &Vec<i64>) -> Self {
    if self.iota.is_some() {
      assert_eq!(TileAssignment::product(new_dimensions),
        self.iota.as_ref().unwrap().num_elements());
      let iota = IotaTileAssignment::new_detail(new_dimensions,
          self.iota.as_ref().unwrap().reshape_dims(),
          self.iota.as_ref().unwrap().transpose_perm());
      return TileAssignment::new_from_iota(iota);
    } else if self.array.is_some() {
      let mut reshaped = self.array.as_ref().unwrap().clone();
      reshaped.reshape(new_dimensions);
      return TileAssignment::new_from_array(reshaped);
    } else if self.array_2d.is_some() {
      let mut reshaped = self.array_2d.as_ref().unwrap().clone();
      reshaped.reshape(new_dimensions);
      return TileAssignment::new_from_array_2d(reshaped);
    }
    unreachable!()
  }

  fn product(dims: &Vec<i64>) -> i64 {
    if dims.is_empty() { return 0; }
    let mut product = 1;
    for dim in dims {
      product *= dim;
    }
    product
  }

  // Returns a tile assignment transposd using the given dimension permutations.
  // REQUIRES: `perm` must a an array of num_dimensions elements, with unique
  // values within [0, num_dimensions).
  pub fn transpose(&self, perm: &Vec<i64>) -> Self {
    let kind = get_transpose_kind(self.dimensions(), perm);
    if kind == TransposeKind::Noop {
      return self.clone();
    }
    if self.iota.is_some() {
      let transposed =
        self.iota.as_ref().unwrap().transpose(perm);
      if transposed.is_some() {
        return TileAssignment::new_from_iota(transposed.unwrap());
      }
    } else if self.array.is_some() {
      let mut array = self.array.as_ref().unwrap().clone();
      array.transpose_dimensions(perm);
      return TileAssignment::new_from_array(array);
    } else if self.array_2d.is_some() {
      let mut array_2d = self.array_2d.as_ref().unwrap().clone();
      array_2d.transpose_dimensions(perm);
      return TileAssignment::new_from_array_2d(array_2d);
    }
    unreachable!()
  }

  pub fn print_array(&self, printer: &mut dyn Printer) {
    if self.iota.is_some() {
      self.iota.as_ref().unwrap().print_array(printer);
    } else {
      if self.array.is_some() {
        append_join(printer, self.array().values(), ",".to_string());
      } else if self.array_2d.is_some() {
        append_join(printer, self.array_2d().values(), ",".to_string());
      }
    }
  }

  pub fn print(&self, printer: &mut dyn Printer) {
    if self.iota.is_some() {
      printer.append(&"devices=".to_string());
      self.iota.as_ref().unwrap().print(printer);
    } else if self.array.is_some() {
      printer.append(&"devices=[".to_string());
      append_join(printer, self.array().dimensions(), ",".to_string());
      printer.append(&"]".to_string());
      append_join(printer, self.array().values(), ",".to_string());
    } else if self.array_2d.is_some() {
      printer.append(&"devices=[".to_string());
      append_join(printer, self.array_2d().dimensions(), ",".to_string());
      printer.append(&"]".to_string());
      append_join(printer, self.array_2d().values(), ",".to_string());
    }
  }

  pub fn array_to_string(&self) -> String {
    let mut printer = StringPrinter::new();
    self.print_array(&mut printer);
    printer.to_string()
  }

  pub fn to_string(&self) -> String {
    let mut printer = StringPrinter::new();
    self.print(&mut printer);
    printer.to_string()
  }

  pub fn uses_device(&self, device: i64) -> bool {
    if self.iota.is_some() {
      device < self.iota.as_ref().unwrap().num_elements()
    } else {
      if self.array.is_some() {
        for i in self.array.as_ref().unwrap().values() {
          if device == *i { return true; }
        }
      }
      return false;
    }
  }

  // Returns non-nullopt iota tile assignment iff it holds that format.
  pub fn iota(&self) -> &Option<IotaTileAssignment> {
    &self.iota
  }

  // Returns reference to the full array representation. If it holds iota
  // format, reference to a lazily materialized array is returned.
  pub fn array(&self) -> &Array<i64> {
    self.array.as_ref().unwrap()
  }

  pub fn mutable_array(&mut self) -> &mut Array<i64> {
    self.array.as_mut().unwrap()
  }

  pub fn array_2d(&self) -> &Array2D<i64> {
    self.array_2d.as_ref().unwrap()
  }

  fn replicated_array() -> Array<i64> {
    Array::new(&vec![0])
  }

  fn maybe_materializa_full_array(&mut self) {
    if self.array.is_none() {
      assert!(self.iota.is_some());
      self.array = Some(self.iota.as_ref().unwrap().to_array());
    }
  }
}

// Helper function to canonicalize reshape_dims and transpose_perm of an
// IotaTileAssignment, below shows some examples of the process of
// canonicalization, the format is [reshape_dims]T(transpose_perm),
// transpose_perm can be omitted if transpose is noop.
//
// [3,4,5] => [12,1,5] => [12,5] => [60,1] => [60]
//
// [3,4,5]T(2,1,0)
//
// [3,4,5]T(1,2,0) => [3,20]T(1,0)
//
// [3,4,5]T(1,0,2)
//
// [3,4,5]T(2,0,1) => [12,5]T(1,0)
//
// [3,4,5]T(2,1,0)
//
// [1,3,1,4,1,5]T(4,3,2,5,1,0) => [3,4,5]T(1,2,0) => [3,20,1]T(1,0,2) =>
// [3,20]T(1,0)
fn cannonicalize_iota_dims(dims: &mut Vec<i64>, perm: &mut Vec<i64>) {
  debug_assert!(dims.len() == perm.len());
  if dims.len() <= 1 {
    return;
  }
  let mut old_to_new_dims: Vec<i64> = vec![0; dims.len()];
  loop {
    let mut changed = false;
    let mut new_ndims = 0;
    // Remove all dimensions of size one.
    for i in 0..dims.len() {
      if dims[i] == 1 {
        old_to_new_dims[i] = -1;
      } else {
        old_to_new_dims[i] = new_ndims;
        new_ndims += 1;
      }
    }
    if (new_ndims as usize) != dims.len() {
      let mut new_idx = 0;
      for i in 0..dims.len() {
        let new_dim = old_to_new_dims[i];
        if new_dim >= 0 {
          dims[new_dim as usize] = dims[i];
        }
        let new_perm_dim = old_to_new_dims[perm[i] as usize];
        if new_perm_dim >= 0 {
          perm[new_idx] = new_perm_dim;
          new_idx += 1;
          debug_assert!(new_idx <= new_ndims as usize);
        }
      }
      let perm_after = perm.split_at(new_ndims as usize);
      *perm = perm_after.0.to_vec();
      let dims_after = dims.split_at(new_ndims as usize);
      *dims = dims_after.0.to_vec();
    }
    // Merge subranges of dimensions that are major to minor order into single
    // dimensions of size of their product. The merged dimension is placed at
    // the first dimension of the subrange, and the other merged dimensions
    // are set to 1, which are then removed. `remove_one_dims` is always
    // called right before this, so it can assume there is no size one
    // dimension.
    let n = dims.len();
    let mut base = 0;
    for i in 1..n {
      let base_dim = perm[base] as usize;
      let dim = perm[i] as usize;
      if base_dim + (i - base) == dim {
        dims[base_dim] *= dims[dim];
        dims[dim] = 1;
        changed = true;
      } else {
        base = i;
      }
    }
    if !changed {
      break;
    }
  }
}

/*
fn extract_common_factor_sequence(
  array1: &Vec<i64>, array2: &Vec<i64>) -> Vec<i64>
{
  let mut result = vec![];
  let index1 = 0;
  let index2 = 0;
  let mut val1 = 1;
  let mut val2 = 1;

  while index1 < array1.len() || index2 < array2.len() || val1 > 1 || val2 > 1 {
    while val1 == 1 && index1 < array1.len() {
      val1 = array1[index2+1];
    }
    while val2 == 1 && index2 < array2.len() {
      val2 = array2[index2+1];
    }
    if val1 == 1 && val2 == 1 {
      break;
    }
    if val1 == 1 || val2 == 1 {
      return vec![];
    }
    let common = i64::min(val1, val2);
    if val1 & common != 0 || val2 & common != 0 {
      return vec![];
    }
    result.push(common);
    val1 /= common;
    val2 /= common;
  }
  result
}
*/

/*
pub struct SubDimInfo {
  tile_dim_index: i64,
  tile_sub_dim_index: i64,
  reshape_dim_index: i64,
  size: i64
}

impl SubDimInfo {
  pub fn new(
    tile_dim_index: i64,
    tile_sub_dim_index: i64,
    reshape_dim_index: i64,
    size: i64) -> Self
  {
    SubDimInfo {
      tile_dim_index: tile_dim_index,
      tile_sub_dim_index: tile_sub_dim_index,
      reshape_dim_index: reshape_dim_index,
      size: size
    }
  }
}

fn get_ordered_sub_dims(
  dims: &Vec<i64>,
  reshape_dims: &Vec<i64>,
  transpose_perm: &Vec<i64>) -> Result<Vec<SubDimInfo>, String>
{
  let mut device_shape = vec![];
  device_shape.reserve(transpose_perm.len());
  for perm_index in transpose_perm {
    device_shape.push(reshape_dims[*perm_index as usize]);
  }

  let axis_sizes =
    extract_common_factor_sequence(dims, &device_shape);
  if axis_sizes.is_empty() {
    // TODO
  }

  let mut sub_dims = vec![];
  sub_dims.reserve(axis_sizes.len());

  let mut tile_dim_index = dims.len() - 1;
  let mut trans_perm_index = transpose_perm.len() - 1;
  let mut acc_tile_size = 1;
  let mut acc_device_size = 1;
  let mut sub_dim = 0;

  let mut index = axis_sizes.len();
  while index >= 0 {
    let axis_size = axis_sizes[index];
    while dims[tile_dim_index] == 1 {
      tile_dim_index -= 1;
    }
    sub_dims.push(SubDimInfo::new(
      tile_dim_index as i64,
      sub_dim,
      transpose_perm[trans_perm_index],
      axis_size));
    sub_dim += 1;

    acc_tile_size *= axis_size;
    acc_device_size *= axis_size;
    if dims[tile_dim_index] == acc_tile_size {
      tile_dim_index -= 1;
      acc_tile_size = 1;
      sub_dim = 0;
    }
    if device_shape[trans_perm_index] == acc_device_size {
      acc_device_size = 1;
      trans_perm_index -= 1;
    }
    index -= 1;
  }

  // TODO:  sort sub_dims
  Ok(sub_dims)
}

fn get_ordered_sub_dims_from_iota_tile_assignment(
  iota: &IotaTileAssignment) -> Option<Vec<SubDimInfo>>
{
  let result = get_ordered_sub_dims(
    iota.dims(), iota.reshape_dims(), iota.transpose_perm());
  if result.is_err() {
    return None;
  }
  Some(result.unwrap())   
}

pub struct AnalyzeTileAssignmentResult {
  sub_dims: Vec<SubDimInfo>,
  local_mesh: Vec<i64>,
  iota: Option<IotaTileAssignment>
}

impl AnalyzeTileAssignmentResult {
  pub fn new(
    sub_dims: Vec<SubDimInfo>,
    local_mesh: Vec<i64>,
    iota: Option<IotaTileAssignment>) -> Self
  {
    AnalyzeTileAssignmentResult { sub_dims, local_mesh, iota }
  }
}

pub fn analyze_tile_assignment(
  tile_assignment: &mut TileAssignment) -> Option<AnalyzeTileAssignmentResult>
{
  // If the input has iota tile assignment (the corresponding HloSharding is in
  // V2 format), we use GetOrderedSubDimsFromIotaTileAssignment.
  if tile_assignment.iota().is_some() {
    let sub_dims = get_ordered_sub_dims_from_iota_tile_assignment(
      tile_assignment.iota().as_ref().unwrap());
    assert!(sub_dims.is_some());

    let mut mesh = vec![];
    mesh.reserve(sub_dims.as_ref().unwrap().len());
    for sub_dim_info in sub_dims.as_ref().unwrap() {
      mesh.push(sub_dim_info.size);
    }
    return Some(AnalyzeTileAssignmentResult::new(
      sub_dims.unwrap(), mesh, tile_assignment.iota.clone()));
  }

  // If the input is a full array tile assignment (the corresponding HloSharding
  // is in V1 format), we try to detect if it's an iota tile assignment.
  // We try all permutations of the tile assignment dimensions to see if any
  // matches the original array.
  if tile_assignment.iota.is_none() {
    // If the input is a full array tile assignment (the corresponding
    // HloSharding is in V1 format), we try to detect if it's an identity iota
    // tile assignment.
    let mut transpose_perm = vec![];
    for i in 0..tile_assignment.num_dimensions() {
      transpose_perm.push(i as i64);
    }
    let sub_dims = get_ordered_sub_dims(
      tile_assignment.dimensions(),
      tile_assignment.dimensions(),
      &transpose_perm);
    if sub_dims.is_ok() {
      let iota = IotaTileAssignment::new_from(
        tile_assignment.dimensions(),
        tile_assignment.dimensions(),
        &transpose_perm);
      let mut is_iota = true;
      let mut func = |index: &Vec<i64>, device_id: &mut i64| {
        if *device_id != iota.value_at(index) {
          is_iota = false;
        }
      };
      tile_assignment.mutable_array().each(&mut func);
      if is_iota {
        let mut mesh = vec![];
        mesh.reserve(sub_dims.as_ref().unwrap().len());
        for info in sub_dims.as_ref().unwrap() {
          mesh.push(info.size);
        }
        return Some(AnalyzeTileAssignmentResult::new(
          sub_dims.unwrap(), mesh, Some(iota)));
      }
    }
  }
  None
}
*/

#[cfg(test)]
mod tests {
  use  super::*;
/*
  fn to_vector_using_each(tile: &mut TileAssignment) -> Vec<i64> {
    let mut result = vec![];
    let mut func = |_index: &Vec<i64>, device: &mut i64| {
      result.push(*device);
    };
    tile.each(&mut func);
    result
  }
*/

  #[test]
  fn test_iota_create() {
    // Test with dims only
    let iota_1 =
      IotaTileAssignment::new_1d(&vec![2, 3]);
    assert_eq!(iota_1.dims(), &vec![2, 3]);
    assert_eq!(iota_1.reshape_dims(), &vec![6]);
    assert_eq!(iota_1.transpose_perm(), &vec![0]);
    assert_eq!(iota_1.num_elements(), 6);

    // Test with reshape_dims and transpose_perm
    let iota_2 = IotaTileAssignment::new_from(
      &vec![2, 6],
      &vec![3, 4],
      &vec![0, 1]);
    assert_eq!(iota_2.dims(), &vec![2, 6]);
    assert_eq!(iota_2.reshape_dims(), &vec![12]);
    assert_eq!(iota_2.transpose_perm(), &vec![0]);
    assert_eq!(iota_2.num_elements(), 12);

    // Test canonicalization: remove size one dims
    let iota_3 = IotaTileAssignment::new_from(
      &vec![1, 3, 1, 4, 1, 5],
      &vec![1, 3, 1, 4, 1, 5],
      &vec![4, 3, 2, 5, 1, 0]);
    assert_eq!(iota_3.dims(), &vec![1, 3, 1, 4, 1, 5]);
    assert_eq!(iota_3.reshape_dims(), &vec![3, 20]);
    assert_eq!(iota_3.transpose_perm(), &vec![1, 0]);

    // Test canonicalization: merge major to minor
    let iota_4 = IotaTileAssignment::new_from(
      &vec![2, 3, 4],
      &vec![2, 3, 4],
      &vec![0, 1, 2]);
    assert_eq!(iota_4.reshape_dims(), &vec![24]);
    assert_eq!(iota_4.transpose_perm(), &vec![0]);

    let iota_5 = IotaTileAssignment::new_from(
      &vec![2, 3, 4],
      &vec![2, 3, 4],
      &vec![1, 0, 2]);
    assert_eq!(iota_5.reshape_dims(), &vec![2, 3, 4]);
    assert_eq!(iota_5.transpose_perm(), &vec![1, 0, 2]);
  }

  #[test]
  fn test_to_array() {
    let iota = IotaTileAssignment::new_from(
      &vec![2, 3], &vec![6], &vec![0]);
    let array = iota.to_array();
    let expected =
      Array2D::new_from(&vec![vec![0, 1, 2], vec![3, 4, 5]]);
    assert_eq!(array.values(), expected.values());

    let iota_2 = IotaTileAssignment::new_from(
      &vec![3, 2], &vec![2, 3], &vec![1, 0]);
    let array_2 = iota_2.to_array();
    let expected_2 =
      Array2D::new_from(&vec![vec![0, 3], vec![1, 4], vec![2, 5]]);
    assert_eq!(array_2.values(), expected_2.values());

    let iota_3 = IotaTileAssignment::new_from(
      &vec![3, 4, 5], &vec![3, 4, 5], &vec![2, 0, 1]);
    let array_3 = iota_3.to_array();
    let mut expected_3 = Array::new(&vec![3, 4, 5]);
    expected_3.fill_iota(0);
    expected_3.transpose_dimensions(&vec![2, 0, 1]);
    expected_3.reshape(&vec![3, 4, 5]);
    assert_eq!(array_3.values(), expected_3.values());
  }

  #[test]
  fn test_iota_transpose() {
    let iota = IotaTileAssignment::new_from(
      &vec![2, 3], &vec![6], &vec![0]);
    
    // Noop transpose
    let transposed_1 = iota.transpose(&vec![0, 1]);
    assert!(transposed_1.is_some());
    assert_eq!(transposed_1.as_ref().unwrap().dims(), &vec![2, 3]);
    assert_eq!(transposed_1.as_ref().unwrap().reshape_dims(), &vec![6]);
    assert_eq!(transposed_1.as_ref().unwrap().transpose_perm(), &vec![0]);

    // Reshape transpose
    let iota_2 = IotaTileAssignment::new_from(
      &vec![2, 1, 3], &vec![6], &vec![0]);
    let transposed_2 = iota_2.transpose(&vec![0, 2, 1]);
    assert!(transposed_2.is_some());
    assert_eq!(transposed_2.as_ref().unwrap().dims(), &vec![2, 3, 1]);
    assert_eq!(transposed_2.as_ref().unwrap().reshape_dims(), &vec![6]);
    assert_eq!(transposed_2.as_ref().unwrap().transpose_perm(), &vec![0]);
  }

  #[test]
  fn test_value_at() {
    let iota = IotaTileAssignment::new_from(
      &vec![2, 3], &vec![6], &vec![0]);
    assert_eq!(iota.value_at(&vec![0, 0]), 0);
    assert_eq!(iota.value_at(&vec![0, 1]), 1);
    assert_eq!(iota.value_at(&vec![1, 0]), 3);
    assert_eq!(iota.value_at(&vec![1, 2]), 5);

    let iota2 = IotaTileAssignment::new_from(
      &vec![3, 2], &vec![2, 3], &vec![1, 0]);
    assert_eq!(iota2.value_at(&vec![0, 0]), 0);
    assert_eq!(iota2.value_at(&vec![0, 1]), 3);
    assert_eq!(iota2.value_at(&vec![1, 0]), 1);
    assert_eq!(iota2.value_at(&vec![2, 1]), 5);
  }

  #[test]
  fn test_to_string() {
    let iota = IotaTileAssignment::new_1d(&vec![2, 3]);
    assert_eq!(iota.array_to_string(), "[6]".to_string());
    assert_eq!(iota.to_string(), "[2,3]<=[6]".to_string());

    let iota2 = IotaTileAssignment::new_from(
      &vec![2, 6], &vec![3, 4], &vec![0, 1]);
    assert_eq!(iota2.array_to_string(), "[12]".to_string());
    assert_eq!(iota2.to_string(), "[2,6]<=[12]".to_string());

    let iota3 = IotaTileAssignment::new_from(
      &vec![3, 4, 5], &vec![3, 4, 5], &vec![2, 0, 1]);
    assert_eq!(iota3.array_to_string(), "[12,5]T(1,0)".to_string());
    assert_eq!(iota3.to_string(), "[3,4,5]<=[12,5]T(1,0)".to_string());
  }

  #[test]
  fn test_from_iota() {
    let iota = IotaTileAssignment::new_1d(&vec![2, 3]);
    let tile_assignment = TileAssignment::new_from_iota(iota);

    assert_eq!(tile_assignment.to_string(), "devices=[2,3]<=[6]".to_string());
    assert_eq!(tile_assignment.dimensions(), &vec![2, 3]);
    assert_eq!(tile_assignment.num_elements(), 6);
    assert_eq!(tile_assignment.value_at(&vec![1, 1]), 4);
  }

  #[test]
  fn test_from_array() {
    let array = Array2D::new_from(&vec![vec![0, 1], vec![2, 3]]);
    let tile_assignment = TileAssignment::new_from_array_2d(array);

    assert_eq!(tile_assignment.to_string(), "devices=[2,2]0,1,2,3".to_string());
    assert_eq!(tile_assignment.array_to_string(), "0,1,2,3".to_string());
    assert_eq!(tile_assignment.dimensions(), &vec![2, 2]);
    assert_eq!(tile_assignment.num_elements(), 4);
    assert_eq!(tile_assignment.value_at(&vec![1, 1]), 3);
  }

  #[test] // FAIL
  fn test_equality() {
    let iota_1 = IotaTileAssignment::new_1d(&vec![2, 3]);
    let iota_2 = IotaTileAssignment::new_1d(&vec![2, 3]);
    let iota_3 = IotaTileAssignment::new_1d(&vec![3, 2]);
    let ta_1 = TileAssignment::new_from_iota(iota_1);
    let ta_2 = TileAssignment::new_from_iota(iota_2);
    let ta_3 = TileAssignment::new_from_iota(iota_3);

    assert_eq!(ta_1, ta_2);
    assert_ne!(ta_1, ta_3);

    let array_1 = Array2D::new_from(&vec![vec![0, 1], vec![2, 3]]);
    let array_2 = Array2D::new_from(&vec![vec![0, 1], vec![2, 3]]);
    let array_3 = Array2D::new_from(&vec![vec![0, 1], vec![2, 4]]);
    let ta_4 = TileAssignment::new_from_array_2d(array_1);
    let ta_5 = TileAssignment::new_from_array_2d(array_2);
    let ta_6 = TileAssignment::new_from_array_2d(array_3);

    assert_eq!(ta_4, ta_5);
    assert_ne!(ta_4, ta_6);

    let array_iota =
      Array2D::new_from(&vec![vec![0, 1, 2], vec![3, 4, 5]]);
    let ta_7 = TileAssignment::new_from_array_2d(array_iota);
    assert_eq!(ta_1, ta_7); // FAIL

  }

  #[test]
  fn test_reshape() {
    let iota = IotaTileAssignment::new_1d(&vec![2, 6]);
    let ta = TileAssignment::new_from_iota(iota);
    let reshaped = ta.reshape(&vec![3, 4]);

    assert_eq!(reshaped.dimensions(), &vec![3, 4]);
    assert_eq!(reshaped.num_elements(), 12);
    assert_eq!(reshaped.value_at(&vec![1, 1]), 5);

    let array = Array2D::new_from(
      &vec![vec![0, 1, 2, 3], vec![4, 5, 6, 7], vec![8, 9, 10, 11]]);
    let ta_2 = TileAssignment::new_from_array_2d(array);
    let reshaped_2 = ta_2.reshape(&vec![6, 2]);

    assert_eq!(reshaped_2.dimensions(), &vec![6, 2]);
    assert_eq!(reshaped_2.value_at(&vec![1, 1]), 3);
  }

  #[test]
  fn test_tile_transpose() {
    let iota = IotaTileAssignment::new_1d(&vec![2, 3]);
    let ta = TileAssignment::new_from_iota(iota);
    let transposed = ta.transpose(&vec![1, 0]);
    assert_eq!(transposed.dimensions(), &vec![3, 2]);
    assert_eq!(transposed.value_at(&vec![1, 0]), 1);

    let array_2d = Array2D::new_from(&vec![vec![0, 1], vec![2, 3]]);
    let ta2 = TileAssignment::new_from_array_2d(array_2d);
    let transposed2 = ta2.transpose(&vec![1, 0]);
    assert_eq!(transposed2.dimensions(), &vec![2, 2]);
    assert_eq!(transposed2.value_at(&vec![1, 0]), 1);
  }

  #[test] // FAIL
  fn test_materialize_array() {
    let iota = IotaTileAssignment::new_1d(&vec![2, 3]);
    let ta = TileAssignment::new_from_iota(iota);
    assert_eq!(ta.array_2d(), &Array2D::new_from(&vec![vec![0, 1, 2], vec![3, 4, 5]]));
  }

  #[test]
  fn test_each() {
    let iota = IotaTileAssignment::new_1d(&vec![2, 2]);
    let mut ta = TileAssignment::new_from_iota(iota);
    let mut values = vec![];
    let mut func = |indices: &Vec<i64>, value: &mut i64| {
      let mut indices_clone = vec![];
      indices_clone.clone_from(indices);
      values.push((indices_clone, *value));
    };
    ta.each(&mut func);

    assert_eq!(values[0], (vec![0, 0], 0));
    assert_eq!(values[1], (vec![0, 1], 1));
    assert_eq!(values[2], (vec![1, 0], 2));
    assert_eq!(values[3], (vec![1, 1], 3));
  }

  #[test]
  fn test_each_status() {
    unimplemented!()
  }

  #[test]
  fn test_get_ordered_sub_dims() {
    //let dims = vec![6, 35];
    //let reshape_dims = vec![7, 10, 3];
    //let transpose_perm = vec![2, 1, 0];
  }

  #[test]
  fn test_get_ordered_sub_dims_from_iota_tile_assignment() {
    unimplemented!()
  }

  #[test]
  fn test_analyze_tile_assignment() {
    unimplemented!()
  }
}