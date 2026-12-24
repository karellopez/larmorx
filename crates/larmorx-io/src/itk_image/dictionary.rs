// SPDX-License-Identifier: Apache-2.0
//! ITK's `MetaDataDictionary`: the named values an image carries from the file it was read from
//! to the file it is written to.

use std::collections::BTreeMap;

use super::{Component, Samples};

/// A value of the dictionary, by the C++ type ITK stores it as.
#[derive(Clone, Debug, PartialEq)]
pub enum Value {
    /// `std::string`.
    Text(Vec<u8>),
    Float(f32),
    Double(f64),
    Int(i32),
    UnsignedInt(u32),
    Short(i16),
    UnsignedShort(u16),
    Long(i64),
    UnsignedLong(u64),
    Char(i8),
    UnsignedChar(u8),
    Bool(bool),
    /// `std::vector<double>`.
    Doubles(Vec<f64>),
    /// `std::vector<std::vector<double>>`.
    Lists(Vec<Vec<f64>>),
    /// `itk::Matrix<double, n, n>`, by rows.
    Matrix(Vec<Vec<f64>>),
    /// `itk::Array<T>`.
    Array(Samples),
    /// `itk::Matrix<float, 4, 4>` and any type no writer knows how to write.
    Other(&'static str),
}

impl Value {
    /// `GetMetaDataObjectTypeName()`: GCC's `typeid` name.
    pub(super) fn type_name(&self) -> &'static str {
        match self {
            Value::Text(_) => "NSt7__cxx1112basic_stringIcSt11char_traitsIcESaIcEEE",
            Value::Float(_) => "f",
            Value::Double(_) => "d",
            Value::Int(_) => "i",
            Value::UnsignedInt(_) => "j",
            Value::Short(_) => "s",
            Value::UnsignedShort(_) => "t",
            Value::Long(_) => "l",
            Value::UnsignedLong(_) => "m",
            Value::Char(_) => "c",
            Value::UnsignedChar(_) => "h",
            Value::Bool(_) => "b",
            Value::Doubles(_) => "St6vectorIdSaIdEE",
            Value::Lists(_) => "St6vectorIS_IdSaIdEESaIS1_EE",
            Value::Matrix(_) => "N3itk6MatrixE",
            Value::Array(s) => match s.component() {
                Component::U8 => "N3itk5ArrayIhEE",
                Component::I8 => "N3itk5ArrayIcEE",
                Component::U16 => "N3itk5ArrayItEE",
                Component::I16 => "N3itk5ArrayIsEE",
                Component::U32 => "N3itk5ArrayIjEE",
                Component::I32 => "N3itk5ArrayIiEE",
                Component::U64 => "N3itk5ArrayImEE",
                Component::I64 => "N3itk5ArrayIlEE",
                Component::F32 => "N3itk5ArrayIfEE",
                Component::F64 => "N3itk5ArrayIdEE",
            },
            Value::Other(name) => name,
        }
    }
}

/// The dictionary, in the order of its `std::map` (the keys' bytes).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Dictionary(BTreeMap<Vec<u8>, Value>);

impl Dictionary {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    pub fn len(&self) -> usize {
        self.0.len()
    }

    /// `EncapsulateMetaData<T>(dictionary, key, value)`.
    pub fn set(&mut self, key: impl Into<Vec<u8>>, value: Value) {
        self.0.insert(key.into(), value);
    }

    /// `EncapsulateMetaData<std::string>`.
    pub fn text(&mut self, key: impl Into<Vec<u8>>, value: impl Into<Vec<u8>>) {
        self.set(key, Value::Text(value.into()));
    }

    pub fn get(&self, key: &str) -> Option<&Value> {
        self.0.get(key.as_bytes())
    }

    /// `ExposeMetaData<std::string>`: the value when it is a string.
    pub fn get_text(&self, key: &str) -> Option<&[u8]> {
        match self.get(key) {
            Some(Value::Text(t)) => Some(t),
            _ => None,
        }
    }

    /// `ExposeMetaData<double>`.
    pub fn get_double(&self, key: &str) -> Option<f64> {
        match self.get(key) {
            Some(Value::Double(v)) => Some(*v),
            _ => None,
        }
    }

    pub fn iter(&self) -> impl Iterator<Item = (&[u8], &Value)> {
        self.0.iter().map(|(k, v)| (k.as_slice(), v))
    }
}
