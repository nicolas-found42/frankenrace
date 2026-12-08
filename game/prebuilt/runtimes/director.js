let pickHighlight;
(function(){
'use strict';
var $fileLevelThis = this;
var $getOwnPropertyDescriptors = (Object.getOwnPropertyDescriptors || (() => {
  var ownKeysFun;
  if ((((typeof Reflect) !== "undefined") && Reflect.ownKeys)) {
    ownKeysFun = Reflect.ownKeys;
  } else {
    var getOwnPropertySymbols = (Object.getOwnPropertySymbols || ((o) => []));
    ownKeysFun = ((o) => Object.getOwnPropertyNames(o).concat(getOwnPropertySymbols(o)));
  }
  return ((o) => {
    var ownKeys = ownKeysFun(o);
    var descriptors = ({});
    var len = (ownKeys.length | 0);
    var i = 0;
    while ((i !== len)) {
      var key = ownKeys[i];
      Object.defineProperty(descriptors, key, ({
        "configurable": true,
        "enumerable": true,
        "writable": true,
        "value": Object.getOwnPropertyDescriptor(o, key)
      }));
      i = ((i + 1) | 0);
    }
    return descriptors;
  });
})());
function $Char(c) {
  this.c = c;
}
$Char.prototype.toString = (function() {
  return String.fromCharCode(this.c);
});
function $Long(lo, hi) {
  this.l = lo;
  this.h = hi;
}
$Long.prototype.toString = (function() {
  return $s_RTLong__toString__I__I__T(this.l, this.h);
});
function $valueDescription(arg0) {
  return (((typeof arg0) === "number") ? (((arg0 === 0) && ((1 / arg0) < 0)) ? "number(-0)" : (("number(" + arg0) + ")")) : ((arg0 instanceof $Long) ? "long" : ((arg0 instanceof $Char) ? "char" : ((!(!(arg0 && arg0.$classData))) ? arg0.$classData.name : (typeof arg0)))));
}
function $throwClassCastException(arg0, arg1) {
  throw $ct_Lorg_scalajs_linker_runtime_UndefinedBehaviorError__jl_Throwable__(new $c_Lorg_scalajs_linker_runtime_UndefinedBehaviorError(), new $c_jl_ClassCastException((($valueDescription(arg0) + " cannot be cast to ") + arg1)));
}
function $throwArrayCastException(arg0, arg1, arg2) {
  while ((--arg2)) {
    arg1 = ("[" + arg1);
  }
  $throwClassCastException(arg0, arg1);
}
function $throwArrayIndexOutOFBoundsException(arg0) {
  throw $ct_Lorg_scalajs_linker_runtime_UndefinedBehaviorError__jl_Throwable__(new $c_Lorg_scalajs_linker_runtime_UndefinedBehaviorError(), new $c_jl_ArrayIndexOutOfBoundsException(((arg0 === null) ? null : ("" + arg0))));
}
function $throwArrayStoreException(arg0) {
  throw $ct_Lorg_scalajs_linker_runtime_UndefinedBehaviorError__jl_Throwable__(new $c_Lorg_scalajs_linker_runtime_UndefinedBehaviorError(), new $c_jl_ArrayStoreException(((arg0 === null) ? null : $valueDescription(arg0))));
}
function $throwNegativeArraySizeException() {
  throw $ct_Lorg_scalajs_linker_runtime_UndefinedBehaviorError__jl_Throwable__(new $c_Lorg_scalajs_linker_runtime_UndefinedBehaviorError(), $ct_jl_NegativeArraySizeException__(new $c_jl_NegativeArraySizeException()));
}
function $throwNullPointerException() {
  throw $ct_Lorg_scalajs_linker_runtime_UndefinedBehaviorError__jl_Throwable__(new $c_Lorg_scalajs_linker_runtime_UndefinedBehaviorError(), $ct_jl_NullPointerException__(new $c_jl_NullPointerException()));
}
function $n(arg0) {
  if ((arg0 === null)) {
    $throwNullPointerException();
  }
  return arg0;
}
function $noIsInstance(arg0) {
  throw new TypeError("Cannot call isInstance() on a Class representing a JS trait/object");
}
function $objectClone(arg0) {
  return Object.create(Object.getPrototypeOf(arg0), $getOwnPropertyDescriptors(arg0));
}
function $objectOrArrayClone(arg0) {
  return (arg0.$classData.isArrayClass ? arg0.clone__O() : $objectClone(arg0));
}
function $aJCheckGet(arg0, arg1) {
  if (((arg1 >>> 0) >= (arg0.length >>> 1))) {
    $throwArrayIndexOutOFBoundsException(arg1);
  }
  return (arg1 << 1);
}
function $objectGetClass(arg0) {
  switch ((typeof arg0)) {
    case "string": {
      return $d_T.getClassOf();
    }
    case "number": {
      if ($isInt(arg0)) {
        if ((((arg0 << 24) >> 24) === arg0)) {
          return $d_jl_Byte.getClassOf();
        } else if ((((arg0 << 16) >> 16) === arg0)) {
          return $d_jl_Short.getClassOf();
        } else {
          return $d_jl_Integer.getClassOf();
        }
      } else if ($isFloat(arg0)) {
        return $d_jl_Float.getClassOf();
      } else {
        return $d_jl_Double.getClassOf();
      }
    }
    case "boolean": {
      return $d_jl_Boolean.getClassOf();
    }
    case "undefined": {
      return $d_jl_Void.getClassOf();
    }
    default: {
      if ((arg0 instanceof $Long)) {
        return $d_jl_Long.getClassOf();
      } else if ((arg0 instanceof $Char)) {
        return $d_jl_Character.getClassOf();
      } else if ((!(!(arg0 && arg0.$classData)))) {
        return arg0.$classData.getClassOf();
      } else {
        return null;
      }
    }
  }
}
function $objectClassName(arg0) {
  switch ((typeof arg0)) {
    case "string": {
      return "java.lang.String";
    }
    case "number": {
      if ($isInt(arg0)) {
        if ((((arg0 << 24) >> 24) === arg0)) {
          return "java.lang.Byte";
        } else if ((((arg0 << 16) >> 16) === arg0)) {
          return "java.lang.Short";
        } else {
          return "java.lang.Integer";
        }
      } else if ($isFloat(arg0)) {
        return "java.lang.Float";
      } else {
        return "java.lang.Double";
      }
    }
    case "boolean": {
      return "java.lang.Boolean";
    }
    case "undefined": {
      return "java.lang.Void";
    }
    default: {
      if ((arg0 instanceof $Long)) {
        return "java.lang.Long";
      } else if ((arg0 instanceof $Char)) {
        return "java.lang.Character";
      } else if ((!(!(arg0 && arg0.$classData)))) {
        return arg0.$classData.name;
      } else {
        return $throwNullPointerException();
      }
    }
  }
}
function $dp_booleanValue__Z(instance) {
  if (((typeof instance) === "boolean")) {
    return $f_jl_Boolean__booleanValue__Z(instance);
  } else {
    return instance.booleanValue__Z();
  }
}
function $dp_byteValue__B(instance) {
  if ($isByte(instance)) {
    return $f_jl_Byte__byteValue__B(instance);
  } else {
    return instance.byteValue__B();
  }
}
function $dp_charAt__I__C(instance, x0) {
  if (((typeof instance) === "string")) {
    return $f_T__charAt__I__C(instance, x0);
  } else {
    return instance.charAt__I__C(x0);
  }
}
function $dp_charValue__C(instance) {
  if ((instance instanceof $Char)) {
    return $f_jl_Character__charValue__C(instance.c);
  } else {
    return instance.charValue__C();
  }
}
function $dp_contains__jl_CharSequence__Z(instance, x0) {
  if (((typeof instance) === "string")) {
    return $f_T__contains__jl_CharSequence__Z(instance, x0);
  } else {
    return instance.contains__jl_CharSequence__Z(x0);
  }
}
function $dp_doubleValue__D(instance) {
  if (((typeof instance) === "number")) {
    return $f_jl_Double__doubleValue__D(instance);
  } else {
    return instance.doubleValue__D();
  }
}
function $dp_floatValue__F(instance) {
  if ($isFloat(instance)) {
    return $f_jl_Float__floatValue__F(instance);
  } else {
    return instance.floatValue__F();
  }
}
function $dp_getClass__jl_Class(instance) {
  if (((!(!(instance && instance.$classData))) || (instance === null))) {
    return instance.getClass__jl_Class();
  } else {
    return $c_O.prototype.getClass__jl_Class.call(instance);
  }
}
function $dp_hashCode__I(instance) {
  switch ((typeof instance)) {
    case "string": {
      return $f_T__hashCode__I(instance);
    }
    case "number": {
      return $f_jl_Double__hashCode__I(instance);
    }
    case "boolean": {
      return $f_jl_Boolean__hashCode__I(instance);
    }
    case "undefined": {
      return $f_jl_Void__hashCode__I(instance);
    }
    default: {
      if (((!(!(instance && instance.$classData))) || (instance === null))) {
        return instance.hashCode__I();
      } else if ((instance instanceof $Long)) {
        return $f_jl_Long__hashCode__I(instance.l, instance.h);
      } else if ((instance instanceof $Char)) {
        return $f_jl_Character__hashCode__I(instance.c);
      } else {
        return $c_O.prototype.hashCode__I.call(instance);
      }
    }
  }
}
function $dp_indexOf__T__I(instance, x0) {
  if (((typeof instance) === "string")) {
    return $f_T__indexOf__T__I(instance, x0);
  } else {
    return instance.indexOf__T__I(x0);
  }
}
function $dp_intValue__I(instance) {
  if ($isInt(instance)) {
    return $f_jl_Integer__intValue__I(instance);
  } else {
    return instance.intValue__I();
  }
}
function $dp_java$lang$_String$$thisString__T(instance) {
  if (((typeof instance) === "string")) {
    return $f_T__java$lang$_String$$thisString__T(instance);
  } else {
    return instance.java$lang$_String$$thisString__T();
  }
}
function $dp_length__I(instance) {
  if (((typeof instance) === "string")) {
    return $f_T__length__I(instance);
  } else {
    return instance.length__I();
  }
}
function $dp_longValue__J(instance) {
  if ((instance instanceof $Long)) {
    return $f_jl_Long__longValue__J(instance.l, instance.h);
  } else {
    return instance.longValue__J();
  }
}
function $dp_shortValue__S(instance) {
  if ($isShort(instance)) {
    return $f_jl_Short__shortValue__S(instance);
  } else {
    return instance.shortValue__S();
  }
}
function $dp_toString__T(instance) {
  return ((instance === (void 0)) ? "undefined" : instance.toString());
}
function $checkIntDivisor(arg0) {
  if ((arg0 === 0)) {
    throw new $c_jl_ArithmeticException("/ by zero");
  } else {
    return arg0;
  }
}
function $doubleToInt(arg0) {
  return ((arg0 > 2147483647) ? 2147483647 : ((arg0 < (-2147483648)) ? (-2147483648) : (arg0 | 0)));
}
function $cToS(arg0) {
  return String.fromCharCode(arg0);
}
function $charAt(arg0, arg1) {
  var r = arg0.charCodeAt(arg1);
  if ((r !== r)) {
    throw $ct_Lorg_scalajs_linker_runtime_UndefinedBehaviorError__jl_Throwable__(new $c_Lorg_scalajs_linker_runtime_UndefinedBehaviorError(), $ct_jl_StringIndexOutOfBoundsException__I__(new $c_jl_StringIndexOutOfBoundsException(), arg1));
  } else {
    return r;
  }
}
var $fpBitsDataView = new DataView(new ArrayBuffer(8));
function $floatToBits(arg0) {
  var dataView = $fpBitsDataView;
  dataView.setFloat32(0, arg0, true);
  return dataView.getInt32(0, true);
}
function $floatFromBits(arg0) {
  var dataView = $fpBitsDataView;
  dataView.setInt32(0, arg0, true);
  return dataView.getFloat32(0, true);
}
function $doubleToBits(arg0) {
  var dataView = $fpBitsDataView;
  return $s_RTLong__fromDoubleBits__D__O__J(arg0, dataView);
}
function $doubleFromBits(arg0) {
  var dataView = $fpBitsDataView;
  return $s_RTLong__bitsToDouble__I__I__O__D(arg0.l, arg0.h, dataView);
}
function $resolveSuperRef(arg0, arg1) {
  var getPrototypeOf = Object.getPrototyeOf;
  var getOwnPropertyDescriptor = Object.getOwnPropertyDescriptor;
  var superProto = arg0.prototype;
  while ((superProto !== null)) {
    var desc = getOwnPropertyDescriptor(superProto, arg1);
    if ((desc !== (void 0))) {
      return desc;
    }
    superProto = getPrototypeOf(superProto);
  }
}
function $superGet(arg0, arg1, arg2) {
  var desc = $resolveSuperRef(arg0, arg2);
  if ((desc !== (void 0))) {
    var getter = desc.get;
    return ((getter !== (void 0)) ? getter.call(arg1) : getter.value);
  }
}
function $superSet(arg0, arg1, arg2, arg3) {
  var desc = $resolveSuperRef(arg0, arg2);
  if ((desc !== (void 0))) {
    var setter = desc.set;
    if ((setter !== (void 0))) {
      setter.call(arg1, arg3);
      return (void 0);
    }
  }
  throw new TypeError((("super has no setter '" + arg2) + "'."));
}
function $arraycopyCheckBounds(arg0, arg1, arg2, arg3, arg4) {
  if ((((((arg1 | arg3) | arg4) < 0) || (arg1 > ((arg0 - arg4) | 0))) || (arg3 > ((arg2 - arg4) | 0)))) {
    $throwArrayIndexOutOFBoundsException(null);
  }
}
function $arraycopyGeneric(arg0, arg1, arg2, arg3, arg4) {
  $arraycopyCheckBounds(arg0.length, arg1, arg2.length, arg3, arg4);
  if (((arg0 !== arg2) || (((arg3 - arg1) >>> 0) > (arg4 >>> 0)))) {
    for (var i = 0; (i < arg4); i = ((i + 1) | 0)) {
      arg2[((arg3 + i) | 0)] = arg0[((arg1 + i) | 0)];
    }
  } else {
    for (var i = ((arg4 - 1) | 0); (i >= 0); i = ((i - 1) | 0)) {
      arg2[((arg3 + i) | 0)] = arg0[((arg1 + i) | 0)];
    }
  }
}
function $systemArraycopy(arg0, arg1, arg2, arg3, arg4) {
  arg0.copyTo(arg1, arg2, arg3, arg4);
}
function $systemArraycopyRefs(arg0, arg1, arg2, arg3, arg4) {
  if (arg2.$classData.isAssignableFrom(arg0.$classData)) {
    $arraycopyGeneric(arg0.u, arg1, arg2.u, arg3, arg4);
  } else {
    var srcArray = arg0.u;
    $arraycopyCheckBounds(srcArray.length, arg1, arg2.u.length, arg3, arg4);
    for (var i = 0; (i < arg4); i = ((i + 1) | 0)) {
      arg2.set(((arg3 + i) | 0), srcArray[((arg1 + i) | 0)]);
    }
  }
}
function $systemArraycopyFull(arg0, arg1, arg2, arg3, arg4) {
  var srcData = (arg0 && arg0.$classData);
  if ((srcData === (arg2 && arg2.$classData))) {
    if ((srcData && srcData.isArrayClass)) {
      $systemArraycopy(arg0, arg1, arg2, arg3, arg4);
    } else {
      $throwArrayStoreException(null);
    }
  } else if (((arg0 instanceof $ac_O) && (arg2 instanceof $ac_O))) {
    $systemArraycopyRefs(arg0, arg1, arg2, arg3, arg4);
  } else {
    $throwArrayStoreException(null);
  }
}
var $lastIDHash = 0;
var $idHashCodeMap = new WeakMap();
function $systemIdentityHashCode(obj) {
  switch ((typeof obj)) {
    case "string": {
      return $f_T__hashCode__I(obj);
    }
    case "number": {
      return $f_jl_Double__hashCode__I(obj);
    }
    case "bigint": {
      var biHash = 0;
      if ((obj < BigInt(0))) {
        obj = (~obj);
      }
      while ((obj !== BigInt(0))) {
        biHash = (biHash ^ Number(BigInt.asIntN(32, obj)));
        obj = (obj >> BigInt(32));
      }
      return biHash;
    }
    case "boolean": {
      return (obj ? 1231 : 1237);
    }
    case "undefined": {
      return 0;
    }
    case "symbol": {
      var description = obj.description;
      return ((description === (void 0)) ? 0 : $f_T__hashCode__I(description));
    }
    default: {
      if ((obj === null)) {
        return 0;
      } else {
        var hash = $idHashCodeMap.get(obj);
        if ((hash === (void 0))) {
          hash = (($lastIDHash + 1) | 0);
          $lastIDHash = hash;
          $idHashCodeMap.set(obj, hash);
        }
        return hash;
      }
    }
  }
}
function $isByte(arg0) {
  return ((((typeof arg0) === "number") && (((arg0 << 24) >> 24) === arg0)) && ((1 / arg0) !== (1 / (-0))));
}
function $isShort(arg0) {
  return ((((typeof arg0) === "number") && (((arg0 << 16) >> 16) === arg0)) && ((1 / arg0) !== (1 / (-0))));
}
function $isInt(arg0) {
  return ((((typeof arg0) === "number") && ((arg0 | 0) === arg0)) && ((1 / arg0) !== (1 / (-0))));
}
function $isFloat(arg0) {
  return (((typeof arg0) === "number") && ((arg0 !== arg0) || (Math.fround(arg0) === arg0)));
}
function $bC(arg0) {
  return new $Char(arg0);
}
var $bC0 = $bC(0);
function $bL(arg0, arg1) {
  return new $Long(arg0, arg1);
}
var $bL0 = $bL(0, 0);
function $uV(arg0) {
  return (((arg0 === (void 0)) || (arg0 === null)) ? (void 0) : $throwClassCastException(arg0, "java.lang.Void"));
}
function $uZ(arg0) {
  return ((((typeof arg0) === "boolean") || (arg0 === null)) ? (!(!arg0)) : $throwClassCastException(arg0, "java.lang.Boolean"));
}
function $uC(arg0) {
  return (((arg0 instanceof $Char) || (arg0 === null)) ? ((arg0 === null) ? 0 : arg0.c) : $throwClassCastException(arg0, "java.lang.Character"));
}
function $uB(arg0) {
  return (($isByte(arg0) || (arg0 === null)) ? (arg0 | 0) : $throwClassCastException(arg0, "java.lang.Byte"));
}
function $uS(arg0) {
  return (($isShort(arg0) || (arg0 === null)) ? (arg0 | 0) : $throwClassCastException(arg0, "java.lang.Short"));
}
function $uI(arg0) {
  return (($isInt(arg0) || (arg0 === null)) ? (arg0 | 0) : $throwClassCastException(arg0, "java.lang.Integer"));
}
function $uJ(arg0) {
  return (((arg0 instanceof $Long) || (arg0 === null)) ? ((arg0 === null) ? $bL0 : arg0) : $throwClassCastException(arg0, "java.lang.Long"));
}
function $uF(arg0) {
  return (($isFloat(arg0) || (arg0 === null)) ? (+arg0) : $throwClassCastException(arg0, "java.lang.Float"));
}
function $uD(arg0) {
  return ((((typeof arg0) === "number") || (arg0 === null)) ? (+arg0) : $throwClassCastException(arg0, "java.lang.Double"));
}
function $uT(arg0) {
  return ((((typeof arg0) === "string") || (arg0 === null)) ? ((arg0 === null) ? "" : arg0) : $throwClassCastException(arg0, "java.lang.String"));
}
function $ct_O__($thiz) {
  return $thiz;
}
/** @constructor */
function $c_O() {
}
$c_O.prototype.constructor = $c_O;
/** @constructor */
function $h_O() {
}
$h_O.prototype = $c_O.prototype;
$c_O.prototype.getClass__jl_Class = (function() {
  return $objectGetClass(this);
});
$c_O.prototype.hashCode__I = (function() {
  return $systemIdentityHashCode(this);
});
$c_O.prototype.toString__T = (function() {
  return (($n(this.getClass__jl_Class()).getName__T() + "@") + $n($m_jl_Integer$()).toHexString__I__T(this.hashCode__I()));
});
$c_O.prototype.toString = (function() {
  return this.toString__T();
});
function $ac_O(arg) {
  if (((typeof arg) === "number")) {
    if ((arg < 0)) {
      $throwNegativeArraySizeException();
    }
    this.u = new Array(arg);
    for (var i = 0; (i < arg); (i++)) {
      this.u[i] = null;
    }
  } else {
    this.u = arg;
  }
}
$ac_O.prototype = new $h_O();
$ac_O.prototype.constructor = $ac_O;
$ac_O.prototype.get = (function(i) {
  if (((i >>> 0) >= (this.u.length >>> 0))) {
    $throwArrayIndexOutOFBoundsException(i);
  }
  return this.u[i];
});
$ac_O.prototype.set = (function(i, v) {
  if (((i >>> 0) >= (this.u.length >>> 0))) {
    $throwArrayIndexOutOFBoundsException(i);
  }
  this.u[i] = v;
});
$ac_O.prototype.copyTo = (function(srcPos, dest, destPos, length) {
  $arraycopyGeneric(this.u, srcPos, dest.u, destPos, length);
});
$ac_O.prototype.clone__O = (function() {
  return new $ac_O(this.u.slice());
});
function $ah_O() {
}
$ah_O.prototype = $ac_O.prototype;
function $ac_Z(arg) {
  if (((typeof arg) === "number")) {
    if ((arg < 0)) {
      $throwNegativeArraySizeException();
    }
    this.u = new Array(arg);
    for (var i = 0; (i < arg); (i++)) {
      this.u[i] = false;
    }
  } else {
    this.u = arg;
  }
}
$ac_Z.prototype = new $h_O();
$ac_Z.prototype.constructor = $ac_Z;
$ac_Z.prototype.get = (function(i) {
  if (((i >>> 0) >= (this.u.length >>> 0))) {
    $throwArrayIndexOutOFBoundsException(i);
  }
  return this.u[i];
});
$ac_Z.prototype.set = (function(i, v) {
  if (((i >>> 0) >= (this.u.length >>> 0))) {
    $throwArrayIndexOutOFBoundsException(i);
  }
  this.u[i] = v;
});
$ac_Z.prototype.copyTo = (function(srcPos, dest, destPos, length) {
  $arraycopyGeneric(this.u, srcPos, dest.u, destPos, length);
});
$ac_Z.prototype.clone__O = (function() {
  return new $ac_Z(this.u.slice());
});
function $ac_C(arg) {
  if (((typeof arg) === "number")) {
    if ((arg < 0)) {
      $throwNegativeArraySizeException();
    }
    this.u = new Uint16Array(arg);
  } else {
    this.u = arg;
  }
}
$ac_C.prototype = new $h_O();
$ac_C.prototype.constructor = $ac_C;
$ac_C.prototype.get = (function(i) {
  if (((i >>> 0) >= (this.u.length >>> 0))) {
    $throwArrayIndexOutOFBoundsException(i);
  }
  return this.u[i];
});
$ac_C.prototype.set = (function(i, v) {
  if (((i >>> 0) >= (this.u.length >>> 0))) {
    $throwArrayIndexOutOFBoundsException(i);
  }
  this.u[i] = v;
});
$ac_C.prototype.copyTo = (function(srcPos, dest, destPos, length) {
  $arraycopyCheckBounds(this.u.length, srcPos, dest.u.length, destPos, length);
  dest.u.set(this.u.subarray(srcPos, ((srcPos + length) | 0)), destPos);
});
$ac_C.prototype.clone__O = (function() {
  return new $ac_C(this.u.slice());
});
function $ac_B(arg) {
  if (((typeof arg) === "number")) {
    if ((arg < 0)) {
      $throwNegativeArraySizeException();
    }
    this.u = new Int8Array(arg);
  } else {
    this.u = arg;
  }
}
$ac_B.prototype = new $h_O();
$ac_B.prototype.constructor = $ac_B;
$ac_B.prototype.get = (function(i) {
  if (((i >>> 0) >= (this.u.length >>> 0))) {
    $throwArrayIndexOutOFBoundsException(i);
  }
  return this.u[i];
});
$ac_B.prototype.set = (function(i, v) {
  if (((i >>> 0) >= (this.u.length >>> 0))) {
    $throwArrayIndexOutOFBoundsException(i);
  }
  this.u[i] = v;
});
$ac_B.prototype.copyTo = (function(srcPos, dest, destPos, length) {
  $arraycopyCheckBounds(this.u.length, srcPos, dest.u.length, destPos, length);
  dest.u.set(this.u.subarray(srcPos, ((srcPos + length) | 0)), destPos);
});
$ac_B.prototype.clone__O = (function() {
  return new $ac_B(this.u.slice());
});
function $ac_S(arg) {
  if (((typeof arg) === "number")) {
    if ((arg < 0)) {
      $throwNegativeArraySizeException();
    }
    this.u = new Int16Array(arg);
  } else {
    this.u = arg;
  }
}
$ac_S.prototype = new $h_O();
$ac_S.prototype.constructor = $ac_S;
$ac_S.prototype.get = (function(i) {
  if (((i >>> 0) >= (this.u.length >>> 0))) {
    $throwArrayIndexOutOFBoundsException(i);
  }
  return this.u[i];
});
$ac_S.prototype.set = (function(i, v) {
  if (((i >>> 0) >= (this.u.length >>> 0))) {
    $throwArrayIndexOutOFBoundsException(i);
  }
  this.u[i] = v;
});
$ac_S.prototype.copyTo = (function(srcPos, dest, destPos, length) {
  $arraycopyCheckBounds(this.u.length, srcPos, dest.u.length, destPos, length);
  dest.u.set(this.u.subarray(srcPos, ((srcPos + length) | 0)), destPos);
});
$ac_S.prototype.clone__O = (function() {
  return new $ac_S(this.u.slice());
});
function $ac_I(arg) {
  if (((typeof arg) === "number")) {
    if ((arg < 0)) {
      $throwNegativeArraySizeException();
    }
    this.u = new Int32Array(arg);
  } else {
    this.u = arg;
  }
}
$ac_I.prototype = new $h_O();
$ac_I.prototype.constructor = $ac_I;
$ac_I.prototype.get = (function(i) {
  if (((i >>> 0) >= (this.u.length >>> 0))) {
    $throwArrayIndexOutOFBoundsException(i);
  }
  return this.u[i];
});
$ac_I.prototype.set = (function(i, v) {
  if (((i >>> 0) >= (this.u.length >>> 0))) {
    $throwArrayIndexOutOFBoundsException(i);
  }
  this.u[i] = v;
});
$ac_I.prototype.copyTo = (function(srcPos, dest, destPos, length) {
  $arraycopyCheckBounds(this.u.length, srcPos, dest.u.length, destPos, length);
  dest.u.set(this.u.subarray(srcPos, ((srcPos + length) | 0)), destPos);
});
$ac_I.prototype.clone__O = (function() {
  return new $ac_I(this.u.slice());
});
function $ac_J(arg) {
  if (((typeof arg) === "number")) {
    if ((arg < 0)) {
      $throwNegativeArraySizeException();
    }
    arg = (arg << 1);
    this.u = new Int32Array(arg);
  } else {
    this.u = arg;
  }
}
$ac_J.prototype = new $h_O();
$ac_J.prototype.constructor = $ac_J;
$ac_J.prototype.set = (function(i, v, w) {
  if (((i >>> 0) >= (((this.u.length >>> 1) | 0) >>> 0))) {
    $throwArrayIndexOutOFBoundsException(i);
  }
  i = (i << 1);
  this.u[i] = v;
  this.u[((i + 1) | 0)] = w;
});
$ac_J.prototype.copyTo = (function(srcPos, dest, destPos, length) {
  $arraycopyCheckBounds(((this.u.length >>> 1) | 0), srcPos, ((dest.u.length >>> 1) | 0), destPos, length);
  dest.u.set(this.u.subarray((srcPos << 1), (((srcPos + length) | 0) << 1)), (destPos << 1));
});
$ac_J.prototype.clone__O = (function() {
  return new $ac_J(this.u.slice());
});
function $ac_F(arg) {
  if (((typeof arg) === "number")) {
    if ((arg < 0)) {
      $throwNegativeArraySizeException();
    }
    this.u = new Float32Array(arg);
  } else {
    this.u = arg;
  }
}
$ac_F.prototype = new $h_O();
$ac_F.prototype.constructor = $ac_F;
$ac_F.prototype.get = (function(i) {
  if (((i >>> 0) >= (this.u.length >>> 0))) {
    $throwArrayIndexOutOFBoundsException(i);
  }
  return this.u[i];
});
$ac_F.prototype.set = (function(i, v) {
  if (((i >>> 0) >= (this.u.length >>> 0))) {
    $throwArrayIndexOutOFBoundsException(i);
  }
  this.u[i] = v;
});
$ac_F.prototype.copyTo = (function(srcPos, dest, destPos, length) {
  $arraycopyCheckBounds(this.u.length, srcPos, dest.u.length, destPos, length);
  dest.u.set(this.u.subarray(srcPos, ((srcPos + length) | 0)), destPos);
});
$ac_F.prototype.clone__O = (function() {
  return new $ac_F(this.u.slice());
});
function $ac_D(arg) {
  if (((typeof arg) === "number")) {
    if ((arg < 0)) {
      $throwNegativeArraySizeException();
    }
    this.u = new Float64Array(arg);
  } else {
    this.u = arg;
  }
}
$ac_D.prototype = new $h_O();
$ac_D.prototype.constructor = $ac_D;
$ac_D.prototype.get = (function(i) {
  if (((i >>> 0) >= (this.u.length >>> 0))) {
    $throwArrayIndexOutOFBoundsException(i);
  }
  return this.u[i];
});
$ac_D.prototype.set = (function(i, v) {
  if (((i >>> 0) >= (this.u.length >>> 0))) {
    $throwArrayIndexOutOFBoundsException(i);
  }
  this.u[i] = v;
});
$ac_D.prototype.copyTo = (function(srcPos, dest, destPos, length) {
  $arraycopyCheckBounds(this.u.length, srcPos, dest.u.length, destPos, length);
  dest.u.set(this.u.subarray(srcPos, ((srcPos + length) | 0)), destPos);
});
$ac_D.prototype.clone__O = (function() {
  return new $ac_D(this.u.slice());
});
function $TypeData() {
  this.constr = (void 0);
  this.ancestors = null;
  this.componentData = null;
  this.arrayBase = null;
  this.arrayDepth = 0;
  this.zero = null;
  this.arrayEncodedName = "";
  this._classOf = (void 0);
  this._arrayOf = (void 0);
  this.isAssignableFromFun = (void 0);
  this.wrapArray = (void 0);
  this.isJSType = false;
  this.name = "";
  this.isPrimitive = false;
  this.isInterface = false;
  this.isArrayClass = false;
  this.isInstance = (void 0);
}
$TypeData.prototype.initPrim = (function(zero, arrayEncodedName, displayName, arrayClass, typedArrayClass) {
  this.ancestors = ({});
  this.zero = zero;
  this.arrayEncodedName = arrayEncodedName;
  var self = this;
  this.isAssignableFromFun = ((that) => (that === self));
  this.name = displayName;
  this.isPrimitive = true;
  this.isInstance = ((obj) => false);
  if ((arrayClass !== (void 0))) {
    this._arrayOf = new $TypeData().initSpecializedArray(this, arrayClass, typedArrayClass, (arrayEncodedName === "J"));
  }
  return this;
});
$TypeData.prototype.initClass = (function(kindOrCtor, fullName, ancestors, isInstance) {
  var internalName = Object.getOwnPropertyNames(ancestors)[0];
  this.ancestors = ancestors;
  this.arrayEncodedName = (("L" + fullName) + ";");
  this.isAssignableFromFun = ((that) => (!(!that.ancestors[internalName])));
  this.isJSType = (kindOrCtor === 2);
  this.name = fullName;
  this.isInterface = (kindOrCtor === 1);
  this.isInstance = (isInstance || ((obj) => (!(!((obj && obj.$classData) && obj.$classData.ancestors[internalName])))));
  if (((typeof kindOrCtor) !== "number")) {
    kindOrCtor.prototype.$classData = this;
  }
  return this;
});
$TypeData.prototype.initSpecializedArray = (function(componentData, arrayClass, typedArrayClass, isLongArray, isAssignableFromFun) {
  arrayClass.prototype.$classData = this;
  var name = ("[" + componentData.arrayEncodedName);
  this.constr = arrayClass;
  this.ancestors = ({
    jl_Cloneable: 1,
    Ljava_io_Serializable: 1
  });
  this.componentData = componentData;
  this.arrayBase = componentData;
  this.arrayDepth = 1;
  this.arrayEncodedName = name;
  this.name = name;
  this.isArrayClass = true;
  var self = this;
  this.isAssignableFromFun = (isAssignableFromFun || ((that) => (self === that)));
  this.wrapArray = (isLongArray ? ((array) => {
    var len = (array.length | 0);
    var result = new arrayClass(len);
    var u = result.u;
    for (var i = 0; (i < len); i = ((i + 1) | 0)) {
      var srcElem = array[i];
      u[(i << 1)] = srcElem.l;
      u[(((i << 1) + 1) | 0)] = srcElem.h;
    }
    return result;
  }) : (typedArrayClass ? ((array) => new arrayClass(new typedArrayClass(array))) : ((array) => new arrayClass(array))));
  this.isInstance = ((obj) => (obj instanceof arrayClass));
  return this;
});
$TypeData.prototype.initArray = (function(componentData) {
  function ArrayClass(arg) {
    if (((typeof arg) === "number")) {
      if ((arg < 0)) {
        $throwNegativeArraySizeException();
      }
      this.u = new Array(arg);
      for (var i = 0; (i < arg); (i++)) {
        this.u[i] = null;
      }
    } else {
      this.u = arg;
    }
  }
  ArrayClass.prototype = new $ah_O();
  ArrayClass.prototype.constructor = ArrayClass;
  ArrayClass.prototype.set = (function(i, v) {
    if (((i >>> 0) >= (this.u.length >>> 0))) {
      $throwArrayIndexOutOFBoundsException(i);
    }
    if ((((v !== null) && (!componentData.isJSType)) && (!componentData.isInstance(v)))) {
      $throwArrayStoreException(v);
    }
    this.u[i] = v;
  });
  ArrayClass.prototype.copyTo = (function(srcPos, dest, destPos, length) {
    $arraycopyGeneric(this.u, srcPos, dest.u, destPos, length);
  });
  ArrayClass.prototype.clone__O = (function() {
    return new ArrayClass(this.u.slice());
  });
  ArrayClass.prototype.$classData = this;
  var arrayBase = (componentData.arrayBase || componentData);
  var arrayDepth = (componentData.arrayDepth + 1);
  var name = ("[" + componentData.arrayEncodedName);
  this.constr = ArrayClass;
  this.ancestors = ({
    jl_Cloneable: 1,
    Ljava_io_Serializable: 1
  });
  this.componentData = componentData;
  this.arrayBase = arrayBase;
  this.arrayDepth = arrayDepth;
  this.arrayEncodedName = name;
  this.name = name;
  this.isArrayClass = true;
  var isAssignableFromFun = ((that) => {
    var thatDepth = that.arrayDepth;
    return ((thatDepth === arrayDepth) ? arrayBase.isAssignableFromFun(that.arrayBase) : ((thatDepth > arrayDepth) && (arrayBase === $d_O)));
  });
  this.isAssignableFromFun = isAssignableFromFun;
  this.wrapArray = ((array) => new ArrayClass(array));
  var self = this;
  this.isInstance = ((obj) => {
    var data = (obj && obj.$classData);
    return ((!(!data)) && ((data === self) || isAssignableFromFun(data)));
  });
  return this;
});
$TypeData.prototype.getArrayOf = (function() {
  if ((!this._arrayOf)) {
    this._arrayOf = new $TypeData().initArray(this);
  }
  return this._arrayOf;
});
$TypeData.prototype.getClassOf = (function() {
  if ((!this._classOf)) {
    this._classOf = new $c_jl_Class(this);
  }
  return this._classOf;
});
$TypeData.prototype.isAssignableFrom = (function(that) {
  return ((this === that) || this.isAssignableFromFun(that));
});
$TypeData.prototype.cast = (function(obj) {
  if ((((obj !== null) && (!this.isJSType)) && (!this.isInstance(obj)))) {
    $throwClassCastException(obj, this.name);
  }
  return obj;
});
$TypeData.prototype.getSuperclass = (function() {
  return (this.parentData ? this.parentData.getClassOf() : null);
});
$TypeData.prototype.getComponentType = (function() {
  return (this.componentData ? this.componentData.getClassOf() : null);
});
function $isArrayOf_O(obj, depth) {
  var data = (obj && obj.$classData);
  if ((!data)) {
    return false;
  } else {
    var arrayDepth = data.arrayDepth;
    return ((arrayDepth === depth) ? (!data.arrayBase.isPrimitive) : (arrayDepth > depth));
  }
}
function $isArrayOf_Z(obj, depth) {
  return (!(!(((obj && obj.$classData) && (obj.$classData.arrayDepth === depth)) && (obj.$classData.arrayBase === $d_Z))));
}
function $isArrayOf_C(obj, depth) {
  return (!(!(((obj && obj.$classData) && (obj.$classData.arrayDepth === depth)) && (obj.$classData.arrayBase === $d_C))));
}
function $isArrayOf_B(obj, depth) {
  return (!(!(((obj && obj.$classData) && (obj.$classData.arrayDepth === depth)) && (obj.$classData.arrayBase === $d_B))));
}
function $isArrayOf_S(obj, depth) {
  return (!(!(((obj && obj.$classData) && (obj.$classData.arrayDepth === depth)) && (obj.$classData.arrayBase === $d_S))));
}
function $isArrayOf_I(obj, depth) {
  return (!(!(((obj && obj.$classData) && (obj.$classData.arrayDepth === depth)) && (obj.$classData.arrayBase === $d_I))));
}
function $isArrayOf_J(obj, depth) {
  return (!(!(((obj && obj.$classData) && (obj.$classData.arrayDepth === depth)) && (obj.$classData.arrayBase === $d_J))));
}
function $isArrayOf_F(obj, depth) {
  return (!(!(((obj && obj.$classData) && (obj.$classData.arrayDepth === depth)) && (obj.$classData.arrayBase === $d_F))));
}
function $isArrayOf_D(obj, depth) {
  return (!(!(((obj && obj.$classData) && (obj.$classData.arrayDepth === depth)) && (obj.$classData.arrayBase === $d_D))));
}
function $asArrayOf_O(obj, depth) {
  if (($isArrayOf_O(obj, depth) || (obj === null))) {
    return obj;
  } else {
    $throwArrayCastException(obj, "Ljava.lang.Object;", depth);
  }
}
function $asArrayOf_Z(obj, depth) {
  if (($isArrayOf_Z(obj, depth) || (obj === null))) {
    return obj;
  } else {
    $throwArrayCastException(obj, "Z", depth);
  }
}
function $asArrayOf_C(obj, depth) {
  if (($isArrayOf_C(obj, depth) || (obj === null))) {
    return obj;
  } else {
    $throwArrayCastException(obj, "C", depth);
  }
}
function $asArrayOf_B(obj, depth) {
  if (($isArrayOf_B(obj, depth) || (obj === null))) {
    return obj;
  } else {
    $throwArrayCastException(obj, "B", depth);
  }
}
function $asArrayOf_S(obj, depth) {
  if (($isArrayOf_S(obj, depth) || (obj === null))) {
    return obj;
  } else {
    $throwArrayCastException(obj, "S", depth);
  }
}
function $asArrayOf_I(obj, depth) {
  if (($isArrayOf_I(obj, depth) || (obj === null))) {
    return obj;
  } else {
    $throwArrayCastException(obj, "I", depth);
  }
}
function $asArrayOf_J(obj, depth) {
  if (($isArrayOf_J(obj, depth) || (obj === null))) {
    return obj;
  } else {
    $throwArrayCastException(obj, "J", depth);
  }
}
function $asArrayOf_F(obj, depth) {
  if (($isArrayOf_F(obj, depth) || (obj === null))) {
    return obj;
  } else {
    $throwArrayCastException(obj, "F", depth);
  }
}
function $asArrayOf_D(obj, depth) {
  if (($isArrayOf_D(obj, depth) || (obj === null))) {
    return obj;
  } else {
    $throwArrayCastException(obj, "D", depth);
  }
}
var $d_O = new $TypeData();
$d_O.ancestors = ({});
$d_O.arrayEncodedName = "Ljava.lang.Object;";
$d_O.isAssignableFromFun = ((that) => (!that.isPrimitive));
$d_O.name = "java.lang.Object";
$d_O.isInstance = ((obj) => (obj !== null));
$d_O._arrayOf = new $TypeData().initSpecializedArray($d_O, $ac_O, (void 0), false, ((that) => {
  var thatDepth = that.arrayDepth;
  return ((thatDepth === 1) ? (!that.arrayBase.isPrimitive) : (thatDepth > 1));
}));
$c_O.prototype.$classData = $d_O;
var $d_V = new $TypeData().initPrim((void 0), "V", "void", (void 0), (void 0));
var $d_Z = new $TypeData().initPrim(false, "Z", "boolean", $ac_Z, (void 0));
var $d_C = new $TypeData().initPrim(0, "C", "char", $ac_C, Uint16Array);
var $d_B = new $TypeData().initPrim(0, "B", "byte", $ac_B, Int8Array);
var $d_S = new $TypeData().initPrim(0, "S", "short", $ac_S, Int16Array);
var $d_I = new $TypeData().initPrim(0, "I", "int", $ac_I, Int32Array);
var $d_J = new $TypeData().initPrim($bL0, "J", "long", $ac_J, Int32Array);
var $d_F = new $TypeData().initPrim(0.0, "F", "float", $ac_F, Float32Array);
var $d_D = new $TypeData().initPrim(0.0, "D", "double", $ac_D, Float64Array);
var $typedArraysAreBigEndian = (new Int8Array(new Int32Array([1]).buffer)[0] === 0);
function $constArrayBuffer_B(len, encoded) {
  var buf = new ArrayBuffer(len);
  var view = new DataView(buf);
  var regularChunksEnd = ((encoded.length - 4) | 0);
  var i = 0;
  var j = 0;
  var chunk = 0;
  while (true) {
    chunk = (((encoded.charCodeAt(i) | (encoded.charCodeAt(((i + 1) | 0)) << 8)) | (encoded.charCodeAt(((i + 2) | 0)) << 16)) | (encoded.charCodeAt(((i + 3) | 0)) << 24));
    chunk = ((((chunk - 808464432) | 0) - ((chunk & 1616928864) >>> 3)) | 0);
    chunk = (((chunk & 1056980736) >>> 2) | (chunk & 4128831));
    chunk = (((chunk & 268369920) >>> 4) | (chunk & 4095));
    if ((i === regularChunksEnd)) {
      break;
    }
    view.setUint32(j, chunk, true);
    i = ((i + 4) | 0);
    j = ((j + 3) | 0);
  }
  var trailing = ((len - j) | 0);
  view.setUint8(j, chunk);
  if ((trailing !== 1)) {
    view.setUint8(((j + 1) | 0), (chunk >>> 8));
    if ((trailing === 3)) {
      view.setUint8(((j + 2) | 0), (chunk >>> 16));
    }
  }
  return buf;
}
function $constArrayBuffer_S(len, encoded) {
  var buf = $constArrayBuffer_B((len << 1), encoded);
  if ($typedArraysAreBigEndian) {
    var view = new DataView(buf);
    var i = 0;
    while ((i !== len)) {
      view.putInt16(i, view.getInt16(i, true), false);
      i = ((i + 2) | 0);
    }
  }
  return buf;
}
function $constArrayBuffer_I(len, encoded) {
  var buf = $constArrayBuffer_B((len << 2), encoded);
  if ($typedArraysAreBigEndian) {
    var view = new DataView(buf);
    var i = 0;
    while ((i !== len)) {
      view.putInt32(i, view.getInt32(i, true), false);
      i = ((i + 4) | 0);
    }
  }
  return buf;
}
function $constArrayBuffer_J(len, encoded) {
  return $constArrayBuffer_I((len << 1), encoded);
}
function $constTypedArrayU_I(len, encoded, prevMask) {
  var buf = new Int32Array(len);
  var inLen = (encoded.length | 0);
  var prev = 0;
  var i = 0;
  var j = 0;
  var v = 0;
  while ((i !== inLen)) {
    var c = encoded.charCodeAt(i);
    if ((c < 80)) {
      v = ((v | (c - 48)) << 5);
    } else {
      v = (v | (c - 93));
      prev = (((prev & prevMask) + v) | 0);
      buf[j] = prev;
      j = ((j + 1) | 0);
      v = 0;
    }
    i = ((i + 1) | 0);
  }
  return buf;
}
function $constTypedArrayS_I(len, encoded, prevMask) {
  var buf = new Int32Array(len);
  var inLen = (encoded.length | 0);
  var prev = 0;
  var i = 0;
  var j = 0;
  var v = 0;
  var first = true;
  while ((i !== inLen)) {
    var c = encoded.charCodeAt(i);
    if ((c < 80)) {
      if (first) {
        v = (((c - 48) << 27) >> 22);
        first = false;
      } else {
        v = ((v | (c - 48)) << 5);
      }
    } else {
      if (first) {
        v = (((c - 93) << 27) >> 27);
      } else {
        v = (v | (c - 93));
        first = true;
      }
      prev = (((prev & prevMask) + v) | 0);
      buf[j] = prev;
      j = ((j + 1) | 0);
    }
    i = ((i + 1) | 0);
  }
  return buf;
}
function $constArrRaw_B(len, encoded) {
  return new $ac_B(new Int8Array($constArrayBuffer_B(len, encoded)));
}
function $constArrRaw_S(len, encoded) {
  return new $ac_S(new Int16Array($constArrayBuffer_S(len, encoded)));
}
function $constArrRaw_C(len, encoded) {
  return new $ac_C(new Uint16Array($constArrayBuffer_S(len, encoded)));
}
function $constArrRaw_I(len, encoded) {
  return new $ac_I(new Int32Array($constArrayBuffer_I(len, encoded)));
}
function $constArrRaw_J(len, encoded) {
  return new $ac_J(new Int32Array($constArrayBuffer_J(len, encoded)));
}
function $constArrUVals_I(len, encoded) {
  return new $ac_I($constTypedArrayU_I(len, encoded, 0));
}
function $constArrUDiffs_I(len, encoded) {
  return new $ac_I($constTypedArrayU_I(len, encoded, (-1)));
}
function $constArrSVals_I(len, encoded) {
  return new $ac_I($constTypedArrayS_I(len, encoded, 0));
}
function $constArrSDiffs_I(len, encoded) {
  return new $ac_I($constTypedArrayS_I(len, encoded, (-1)));
}
function $constArrUVals_J(len, encoded) {
  return new $ac_J($constTypedArrayU_I((len << 1), encoded, 0));
}
function $constArrUDiffs_J(len, encoded) {
  return new $ac_J($constTypedArrayU_I((len << 1), encoded, (-1)));
}
function $constArrSVals_J(len, encoded) {
  return new $ac_J($constTypedArrayS_I((len << 1), encoded, 0));
}
function $constArrSDiffs_J(len, encoded) {
  return new $ac_J($constTypedArrayS_I((len << 1), encoded, (-1)));
}
function $s_LBoot__main__AT__V(args) {
  $n($m_LBoot$()).main__AT__V(args);
}
/** @constructor */
function $c_LBoot$() {
  $ct_O__(this);
  $n_LBoot$ = this;
}
$c_LBoot$.prototype = new $h_O();
$c_LBoot$.prototype.constructor = $c_LBoot$;
/** @constructor */
function $h_LBoot$() {
}
$h_LBoot$.prototype = $c_LBoot$.prototype;
$c_LBoot$.prototype.main__AT__V = (function(args) {
});
var $d_LBoot$ = new $TypeData().initClass($c_LBoot$, "Boot$", ({
  LBoot$: 1
}));
var $n_LBoot$;
function $m_LBoot$() {
  if ((!$n_LBoot$)) {
    $n_LBoot$ = new $c_LBoot$();
  }
  return $n_LBoot$;
}
/** @constructor */
function $c_LDirector$() {
  $ct_O__(this);
  $n_LDirector$ = this;
}
$c_LDirector$.prototype = new $h_O();
$c_LDirector$.prototype.constructor = $c_LDirector$;
/** @constructor */
function $h_LDirector$() {
}
$h_LDirector$.prototype = $c_LDirector$.prototype;
$c_LDirector$.prototype.pick__sjs_js_Array__sjs_js_Array__D__sjs_js_Array = (function(times, notes, duration) {
  var best = $s_sr_IntRef__create__I__sr_IntRef((-1));
  var bestScore = $s_sr_IntRef__create__I__sr_IntRef((-1));
  $n($n($m_s_Int$()).until__I__I__sci_Range(0, $uI(notes.length))).foreach__F1__V(new $c_sr_AbstractFunction1_$$Lambda$7afc3dd0acc1681fb022ef921c83979087aaa919(((notes$6, times$6, bestScore$2, best$2) => ((v1$2) => {
    var v1 = v1$2;
    var this$2 = this;
    var notes$1 = notes$6;
    var times$1 = times$6;
    var bestScore$1 = bestScore$2;
    var best$1 = best$2;
    var i = $uI(v1);
    var note = $as_T(notes$1[i]);
    var t = $uD(times$1[i]);
    var nextChange = $n($n($m_s_Int$()).until__I__I__sci_Range(((i + 1) | 0), $uI(notes$1.length))).find__F1__s_Option(new $c_sr_AbstractFunction1_$$Lambda$7afc3dd0acc1681fb022ef921c83979087aaa919(((this\u00f8, notes$4) => ((j$3) => {
      var j = j$3;
      var this$2 = this\u00f8;
      var notes$2 = notes$4;
      var j$2 = $uI(j);
      return $f_T__contains__jl_CharSequence__Z($n($as_T(notes$2[j$2])), "takes the lead");
    }))(this$2, notes$1)));
    var holdsLead = $n(nextChange).forall__F1__Z(new $c_sr_AbstractFunction1_$$Lambda$7afc3dd0acc1681fb022ef921c83979087aaa919(((this\u00f8, times$4, t$3) => ((j$3) => {
      var j = j$3;
      var this$2 = this\u00f8;
      var times$2 = times$4;
      var t$1 = t$3;
      var j$2 = $uI(j);
      return (($uD(times$2[j$2]) - t$1) >= 3000);
    }))(this$2, times$1, t)));
    var afterStop = $n($n($m_s_Int$()).until__I__I__sci_Range(0, i)).exists__F1__Z(new $c_sr_AbstractFunction1_$$Lambda$7afc3dd0acc1681fb022ef921c83979087aaa919(((this\u00f8, notes$5, t$4, times$5) => ((j$3) => {
      var j = j$3;
      var this$2 = this\u00f8;
      var notes$3 = notes$5;
      var t$2 = t$4;
      var times$3 = times$5;
      var j$2 = $uI(j);
      return ($f_T__contains__jl_CharSequence__Z($n($as_T(notes$3[j$2])), "Rejoined") && ((t$2 - $uD(times$3[j$2])) < 4500));
    }))(this$2, notes$1, t, times$1)));
    var score = (($f_T__contains__jl_CharSequence__Z($n(note), "takes the lead") && holdsLead) ? ((80 + (afterStop ? 20 : 0)) | 0) : ($f_T__contains__jl_CharSequence__Z($n(note), "Rejoined") ? 60 : ($f_T__contains__jl_CharSequence__Z($n(note), "Wets fitted") ? 45 : ($f_T__contains__jl_CharSequence__Z($n(note), "Finish") ? 30 : 0))));
    if ((score > $n(bestScore$1).sr_IntRef__f_elem)) {
      $n(best$1).sr_IntRef__f_elem = i;
      $n(bestScore$1).sr_IntRef__f_elem = score;
    }
  }))(notes, times, bestScore, best)));
  return (($n(best).sr_IntRef__f_elem < 0) ? [0.0, $n($m_s_Double$()).min__D__D__D(duration, 7000.0), (-1.0)] : [$n($m_s_Double$()).max__D__D__D(($uD(times[$n(best).sr_IntRef__f_elem]) - 3500), 0.0), $n($m_s_Double$()).min__D__D__D(($uD(times[$n(best).sr_IntRef__f_elem]) + 3000), duration), $n(best).sr_IntRef__f_elem]);
});
var $d_LDirector$ = new $TypeData().initClass($c_LDirector$, "Director$", ({
  LDirector$: 1
}));
var $n_LDirector$;
function $m_LDirector$() {
  if ((!$n_LDirector$)) {
    $n_LDirector$ = new $c_LDirector$();
  }
  return $n_LDirector$;
}
function $f_jl_CharSequence__$init$__V($thiz) {
}
function $ct_jl_IntFloatBits__($thiz) {
  $ct_O__($thiz);
  return $thiz;
}
/** @constructor */
function $c_jl_IntFloatBits() {
}
$c_jl_IntFloatBits.prototype = new $h_O();
$c_jl_IntFloatBits.prototype.constructor = $c_jl_IntFloatBits;
/** @constructor */
function $h_jl_IntFloatBits() {
}
$h_jl_IntFloatBits.prototype = $c_jl_IntFloatBits.prototype;
$c_jl_IntFloatBits.prototype.intOps__O__jl_IntFloatBits$IntOps = (function(x) {
  return new $c_jl_IntFloatBits$IntOps(x, this);
});
function $ct_jl_IntFloatBits$Box__($thiz) {
  $ct_O__($thiz);
  return $thiz;
}
/** @constructor */
function $c_jl_IntFloatBits$Box() {
}
$c_jl_IntFloatBits$Box.prototype = new $h_O();
$c_jl_IntFloatBits$Box.prototype.constructor = $c_jl_IntFloatBits$Box;
/** @constructor */
function $h_jl_IntFloatBits$Box() {
}
$h_jl_IntFloatBits$Box.prototype = $c_jl_IntFloatBits$Box.prototype;
/** @constructor */
function $c_jl_IntFloatBits$IntOps(x, ops) {
  this.jl_IntFloatBits$IntOps__f_java$lang$IntFloatBits$IntOps$$x = null;
  this.jl_IntFloatBits$IntOps__f_java$lang$IntFloatBits$IntOps$$ops = null;
  this.jl_IntFloatBits$IntOps__f_java$lang$IntFloatBits$IntOps$$x = x;
  this.jl_IntFloatBits$IntOps__f_java$lang$IntFloatBits$IntOps$$ops = ops;
  $ct_O__(this);
}
$c_jl_IntFloatBits$IntOps.prototype = new $h_O();
$c_jl_IntFloatBits$IntOps.prototype.constructor = $c_jl_IntFloatBits$IntOps;
/** @constructor */
function $h_jl_IntFloatBits$IntOps() {
}
$h_jl_IntFloatBits$IntOps.prototype = $c_jl_IntFloatBits$IntOps.prototype;
$c_jl_IntFloatBits$IntOps.prototype.java$lang$IntFloatBits$IntOps$$x__O = (function() {
  return this.jl_IntFloatBits$IntOps__f_java$lang$IntFloatBits$IntOps$$x;
});
$c_jl_IntFloatBits$IntOps.prototype.$plus__O__O = (function(y) {
  return $n(this.jl_IntFloatBits$IntOps__f_java$lang$IntFloatBits$IntOps$$ops).add__O__O__O(this.java$lang$IntFloatBits$IntOps$$x__O(), y);
});
$c_jl_IntFloatBits$IntOps.prototype.$minus__O__O = (function(y) {
  return $n(this.jl_IntFloatBits$IntOps__f_java$lang$IntFloatBits$IntOps$$ops).sub__O__O__O(this.java$lang$IntFloatBits$IntOps$$x__O(), y);
});
$c_jl_IntFloatBits$IntOps.prototype.$times__O__O = (function(y) {
  return $n(this.jl_IntFloatBits$IntOps__f_java$lang$IntFloatBits$IntOps$$ops).mul__O__O__O(this.java$lang$IntFloatBits$IntOps$$x__O(), y);
});
$c_jl_IntFloatBits$IntOps.prototype.$up__O__O = (function(y) {
  return $n(this.jl_IntFloatBits$IntOps__f_java$lang$IntFloatBits$IntOps$$ops).xor__O__O__O(this.java$lang$IntFloatBits$IntOps$$x__O(), y);
});
$c_jl_IntFloatBits$IntOps.prototype.$less__O__Z = (function(y) {
  return $n(this.jl_IntFloatBits$IntOps__f_java$lang$IntFloatBits$IntOps$$ops).ilt__O__O__Z(this.java$lang$IntFloatBits$IntOps$$x__O(), y);
});
var $d_jl_IntFloatBits$IntOps = new $TypeData().initClass($c_jl_IntFloatBits$IntOps, "java.lang.IntFloatBits$IntOps", ({
  jl_IntFloatBits$IntOps: 1
}));
function $p_jl_IntegerLong$__parseFail__T__E($thiz, s) {
  $n($m_jl_Integer$()).parseIntFail__T__E(s);
}
function $ps_jl_IntegerLong$__fail$1__T__E(s$1) {
  $p_jl_IntegerLong$__parseFail__T__E($n($m_jl_IntegerLong$()), s$1);
}
/** @constructor */
function $c_jl_IntegerLong$() {
  $ct_O__(this);
  $n_jl_IntegerLong$ = this;
}
$c_jl_IntegerLong$.prototype = new $h_O();
$c_jl_IntegerLong$.prototype.constructor = $c_jl_IntegerLong$;
/** @constructor */
function $h_jl_IntegerLong$() {
}
$h_jl_IntegerLong$.prototype = $c_jl_IntegerLong$.prototype;
$c_jl_IntegerLong$.prototype.parseSignedImpl__T__I__O__jl_IntFloatBits__O = (function(s, radix, overflowBarrier, ops) {
  if ((s === null)) {
    $ps_jl_IntegerLong$__fail$1__T__E(s);
  }
  var len = $f_T__length__I($n(s));
  if ((len === 0)) {
    $ps_jl_IntegerLong$__fail$1__T__E(s);
  }
  var character = $m_jl_Character$();
  var firstChar = $f_T__charAt__I__C($n(s), 0);
  var negative = (firstChar === 45);
  var sign = (negative ? $n(ops).minusOne__O() : $n(ops).zero__O());
  var i = ((negative || (firstChar === 43)) ? 1 : 0);
  if ((i >= len)) {
    $ps_jl_IntegerLong$__fail$1__T__E(s);
  }
  var result = $n(ops).newIntBox__O__jl_IntFloatBits$Box($n(ops).zero__O());
  while ((i !== len)) {
    var digit = $n(ops).fromInt32__I__O($n(character).digitWithValidRadix__I__I__I($f_T__charAt__I__C($n(s), i), radix));
    if (($n($n(ops).intOps__O__jl_IntFloatBits$IntOps(digit)).$less__O__Z($n(ops).zero__O()) || $n(ops).unsigned_$greater__O__O__Z($n(result).apply__O(), overflowBarrier))) {
      $ps_jl_IntegerLong$__fail$1__T__E(s);
    }
    $n(result).update__O__V($n($n(ops).intOps__O__jl_IntFloatBits$IntOps($n($n(ops).intOps__O__jl_IntFloatBits$IntOps($n(result).apply__O())).$times__O__O($n(ops).fromUnsignedInt32__I__O(radix)))).$plus__O__O(digit));
    i = ((i + 1) | 0);
  }
  if ($n(ops).unsigned_$greater__O__O__Z($n(result).apply__O(), $n($n(ops).intOps__O__jl_IntFloatBits$IntOps($n(ops).maxInt__O())).$minus__O__O(sign))) {
    $ps_jl_IntegerLong$__fail$1__T__E(s);
  }
  return $n($n(ops).intOps__O__jl_IntFloatBits$IntOps($n($n(ops).intOps__O__jl_IntFloatBits$IntOps($n(result).apply__O())).$up__O__O(sign))).$minus__O__O(sign);
});
var $d_jl_IntegerLong$ = new $TypeData().initClass($c_jl_IntegerLong$, "java.lang.IntegerLong$", ({
  jl_IntegerLong$: 1
}));
var $n_jl_IntegerLong$;
function $m_jl_IntegerLong$() {
  if ((!$n_jl_IntegerLong$)) {
    $n_jl_IntegerLong$ = new $c_jl_IntegerLong$();
  }
  return $n_jl_IntegerLong$;
}
function $s_jl_Math__min__D__D__D(a, b) {
  return $n($m_jl_Math$()).min__D__D__D(a, b);
}
function $s_jl_Math__min__I__I__I(a, b) {
  return $n($m_jl_Math$()).min__I__I__I(a, b);
}
function $s_jl_Math__max__D__D__D(a, b) {
  return $n($m_jl_Math$()).max__D__D__D(a, b);
}
function $s_jl_Math__abs__I__I(a) {
  return $n($m_jl_Math$()).abs__I__I(a);
}
/** @constructor */
function $c_jl_Math$() {
  $ct_O__(this);
  $n_jl_Math$ = this;
}
$c_jl_Math$.prototype = new $h_O();
$c_jl_Math$.prototype.constructor = $c_jl_Math$;
/** @constructor */
function $h_jl_Math$() {
}
$h_jl_Math$.prototype = $c_jl_Math$.prototype;
$c_jl_Math$.prototype.abs__I__I = (function(a) {
  var sign = (a >> 31);
  return (((a ^ sign) - sign) | 0);
});
$c_jl_Math$.prototype.max__D__D__D = (function(a, b) {
  return $uD(Math.max(a, b));
});
$c_jl_Math$.prototype.min__I__I__I = (function(a, b) {
  return ((a < b) ? a : b);
});
$c_jl_Math$.prototype.min__D__D__D = (function(a, b) {
  return $uD(Math.min(a, b));
});
var $d_jl_Math$ = new $TypeData().initClass($c_jl_Math$, "java.lang.Math$", ({
  jl_Math$: 1
}));
var $n_jl_Math$;
function $m_jl_Math$() {
  if ((!$n_jl_Math$)) {
    $n_jl_Math$ = new $c_jl_Math$();
  }
  return $n_jl_Math$;
}
/** @constructor */
function $c_jl_StackTrace$() {
  $ct_O__(this);
  $n_jl_StackTrace$ = this;
}
$c_jl_StackTrace$.prototype = new $h_O();
$c_jl_StackTrace$.prototype.constructor = $c_jl_StackTrace$;
/** @constructor */
function $h_jl_StackTrace$() {
}
$h_jl_StackTrace$.prototype = $c_jl_StackTrace$.prototype;
$c_jl_StackTrace$.prototype.captureJSError__jl_Throwable__O = (function(throwable) {
  var $x_1 = $n(throwable);
  var reference = (($x_1 instanceof $c_sjs_js_JavaScriptException) ? $x_1.sjs_js_JavaScriptException__f_exception : $x_1);
  var identifyingString = Object.prototype.toString.call(reference);
  return (("[object Error]" === identifyingString) ? reference : (((Error.captureStackTrace === (void 0)) || $uZ(Object.isSealed(throwable))) ? new Error() : (Error.captureStackTrace(throwable), throwable)));
});
var $d_jl_StackTrace$ = new $TypeData().initClass($c_jl_StackTrace$, "java.lang.StackTrace$", ({
  jl_StackTrace$: 1
}));
var $n_jl_StackTrace$;
function $m_jl_StackTrace$() {
  if ((!$n_jl_StackTrace$)) {
    $n_jl_StackTrace$ = new $c_jl_StackTrace$();
  }
  return $n_jl_StackTrace$;
}
function $s_jl_System__getProperty__T__T__T(key, default\u00f8) {
  return $n($m_jl_System$()).getProperty__T__T__T(key, default\u00f8);
}
/** @constructor */
function $c_jl_System$() {
  $ct_O__(this);
  $n_jl_System$ = this;
}
$c_jl_System$.prototype = new $h_O();
$c_jl_System$.prototype.constructor = $c_jl_System$;
/** @constructor */
function $h_jl_System$() {
}
$h_jl_System$.prototype = $c_jl_System$.prototype;
$c_jl_System$.prototype.getProperty__T__T__T = (function(key, default\u00f8) {
  return $n($m_jl_System$SystemProperties$()).getProperty__T__T__T(key, default\u00f8);
});
var $d_jl_System$ = new $TypeData().initClass($c_jl_System$, "java.lang.System$", ({
  jl_System$: 1
}));
var $n_jl_System$;
function $m_jl_System$() {
  if ((!$n_jl_System$)) {
    $n_jl_System$ = new $c_jl_System$();
  }
  return $n_jl_System$;
}
function $p_jl_System$SystemProperties$__loadSystemProperties__O($thiz) {
  var result = ({});
  $n($m_jl_Utils$()).dictSet__O__T__O__V(result, "java.version", "1.8");
  $n($m_jl_Utils$()).dictSet__O__T__O__V(result, "java.vm.specification.version", "1.8");
  $n($m_jl_Utils$()).dictSet__O__T__O__V(result, "java.vm.specification.vendor", "Oracle Corporation");
  $n($m_jl_Utils$()).dictSet__O__T__O__V(result, "java.vm.specification.name", "Java Virtual Machine Specification");
  $n($m_jl_Utils$()).dictSet__O__T__O__V(result, "java.vm.name", "Scala.js");
  $n($m_jl_Utils$()).dictSet__O__T__O__V(result, "java.vm.version", "1.22.0");
  $n($m_jl_Utils$()).dictSet__O__T__O__V(result, "java.specification.version", "1.8");
  $n($m_jl_Utils$()).dictSet__O__T__O__V(result, "java.specification.vendor", "Oracle Corporation");
  $n($m_jl_Utils$()).dictSet__O__T__O__V(result, "java.specification.name", "Java Platform API Specification");
  $n($m_jl_Utils$()).dictSet__O__T__O__V(result, "file.separator", "/");
  $n($m_jl_Utils$()).dictSet__O__T__O__V(result, "path.separator", ":");
  $n($m_jl_Utils$()).dictSet__O__T__O__V(result, "line.separator", "\n");
  return result;
}
/** @constructor */
function $c_jl_System$SystemProperties$() {
  this.jl_System$SystemProperties$__f_dict = null;
  this.jl_System$SystemProperties$__f_properties = null;
  $ct_O__(this);
  $n_jl_System$SystemProperties$ = this;
  this.jl_System$SystemProperties$__f_dict = $p_jl_System$SystemProperties$__loadSystemProperties__O(this);
  this.jl_System$SystemProperties$__f_properties = null;
}
$c_jl_System$SystemProperties$.prototype = new $h_O();
$c_jl_System$SystemProperties$.prototype.constructor = $c_jl_System$SystemProperties$;
/** @constructor */
function $h_jl_System$SystemProperties$() {
}
$h_jl_System$SystemProperties$.prototype = $c_jl_System$SystemProperties$.prototype;
$c_jl_System$SystemProperties$.prototype.getProperty__T__T__T = (function(key, default\u00f8) {
  return ((this.jl_System$SystemProperties$__f_dict !== null) ? $as_T($n($m_jl_Utils$()).dictGetOrElse__O__T__ju_function_Supplier__O(this.jl_System$SystemProperties$__f_dict, key, new $c_ju_function_Supplier_$$Lambda$eb7e9418ce50bc239f265b12f2f2c8a6c548e73b((() => {
    var default$1 = default\u00f8;
    return default$1;
  })))) : $n(this.jl_System$SystemProperties$__f_properties).getProperty__T__T__T(key, default\u00f8));
});
var $d_jl_System$SystemProperties$ = new $TypeData().initClass($c_jl_System$SystemProperties$, "java.lang.System$SystemProperties$", ({
  jl_System$SystemProperties$: 1
}));
var $n_jl_System$SystemProperties$;
function $m_jl_System$SystemProperties$() {
  if ((!$n_jl_System$SystemProperties$)) {
    $n_jl_System$SystemProperties$ = new $c_jl_System$SystemProperties$();
  }
  return $n_jl_System$SystemProperties$;
}
/** @constructor */
function $c_jl_Thread$() {
  this.jl_Thread$__f_SingleThread = null;
  $ct_O__(this);
  $n_jl_Thread$ = this;
  this.jl_Thread$__f_SingleThread = new $c_jl_Thread((void 0));
}
$c_jl_Thread$.prototype = new $h_O();
$c_jl_Thread$.prototype.constructor = $c_jl_Thread$;
/** @constructor */
function $h_jl_Thread$() {
}
$h_jl_Thread$.prototype = $c_jl_Thread$.prototype;
$c_jl_Thread$.prototype.currentThread__jl_Thread = (function() {
  return this.jl_Thread$__f_SingleThread;
});
var $d_jl_Thread$ = new $TypeData().initClass($c_jl_Thread$, "java.lang.Thread$", ({
  jl_Thread$: 1
}));
var $n_jl_Thread$;
function $m_jl_Thread$() {
  if ((!$n_jl_Thread$)) {
    $n_jl_Thread$ = new $c_jl_Thread$();
  }
  return $n_jl_Thread$;
}
function $p_jl_Utils$__safeHasOwnProperty__O__T__Z($thiz, dict, key) {
  return $uZ($n($m_jl_Utils$Cache$()).safeHasOwnProperty__O().call(dict, key));
}
/** @constructor */
function $c_jl_Utils$() {
  $ct_O__(this);
  $n_jl_Utils$ = this;
}
$c_jl_Utils$.prototype = new $h_O();
$c_jl_Utils$.prototype.constructor = $c_jl_Utils$;
/** @constructor */
function $h_jl_Utils$() {
}
$h_jl_Utils$.prototype = $c_jl_Utils$.prototype;
$c_jl_Utils$.prototype.dictGetOrElse__O__T__ju_function_Supplier__O = (function(dict, key, default\u00f8) {
  return (this.dictContains__O__T__Z(dict, key) ? this.dictRawApply__O__T__O(dict, key) : $n(default\u00f8).get__O());
});
$c_jl_Utils$.prototype.dictRawApply__O__T__O = (function(dict, key) {
  return dict[key];
});
$c_jl_Utils$.prototype.dictContains__O__T__Z = (function(dict, key) {
  return $p_jl_Utils$__safeHasOwnProperty__O__T__Z(this, dict, key);
});
$c_jl_Utils$.prototype.dictSet__O__T__O__V = (function(dict, key, value) {
  dict[key] = value;
});
var $d_jl_Utils$ = new $TypeData().initClass($c_jl_Utils$, "java.lang.Utils$", ({
  jl_Utils$: 1
}));
var $n_jl_Utils$;
function $m_jl_Utils$() {
  if ((!$n_jl_Utils$)) {
    $n_jl_Utils$ = new $c_jl_Utils$();
  }
  return $n_jl_Utils$;
}
/** @constructor */
function $c_jl_Utils$Cache$() {
  this.jl_Utils$Cache$__f_safeHasOwnProperty = null;
  $ct_O__(this);
  $n_jl_Utils$Cache$ = this;
  this.jl_Utils$Cache$__f_safeHasOwnProperty = Object.prototype.hasOwnProperty;
}
$c_jl_Utils$Cache$.prototype = new $h_O();
$c_jl_Utils$Cache$.prototype.constructor = $c_jl_Utils$Cache$;
/** @constructor */
function $h_jl_Utils$Cache$() {
}
$h_jl_Utils$Cache$.prototype = $c_jl_Utils$Cache$.prototype;
$c_jl_Utils$Cache$.prototype.safeHasOwnProperty__O = (function() {
  return this.jl_Utils$Cache$__f_safeHasOwnProperty;
});
var $d_jl_Utils$Cache$ = new $TypeData().initClass($c_jl_Utils$Cache$, "java.lang.Utils$Cache$", ({
  jl_Utils$Cache$: 1
}));
var $n_jl_Utils$Cache$;
function $m_jl_Utils$Cache$() {
  if ((!$n_jl_Utils$Cache$)) {
    $n_jl_Utils$Cache$ = new $c_jl_Utils$Cache$();
  }
  return $n_jl_Utils$Cache$;
}
function $f_jl_Void__hashCode__I($thiz) {
  return 0;
}
function $f_jl_Void__toString__T($thiz) {
  return "undefined";
}
var $d_jl_Void = new $TypeData().initClass(0, "java.lang.Void", ({
  jl_Void: 1
}), ((x) => (x === (void 0))));
function $p_ju_Arrays$__binarySearchImpl__O__I__I__O__ju_Comparator__ju_internal_GenericArrayOps$ArrayOps__I($thiz, a, startIndex, endIndex, key, comparator, ops) {
  var _$this = $as_ju_Arrays$($thiz);
  while (true) {
    if ((startIndex === endIndex)) {
      return ((((-startIndex) | 0) - 1) | 0);
    } else {
      var mid = ((((startIndex + endIndex) | 0) >>> 1) | 0);
      var elem = $n(ops).get__O__I__O(a, mid);
      var cmp = $n(comparator).compare__O__O__I(key, elem);
      if ((cmp < 0)) {
        endIndex = mid;
      } else if ((cmp === 0)) {
        return mid;
      } else {
        startIndex = ((mid + 1) | 0);
      }
    }
  }
}
/** @constructor */
function $c_ju_Arrays$() {
  $ct_O__(this);
  $n_ju_Arrays$ = this;
}
$c_ju_Arrays$.prototype = new $h_O();
$c_ju_Arrays$.prototype.constructor = $c_ju_Arrays$;
/** @constructor */
function $h_ju_Arrays$() {
}
$h_ju_Arrays$.prototype = $c_ju_Arrays$.prototype;
$c_ju_Arrays$.prototype.binarySearch__AI__I__I = (function(a, key) {
  return $p_ju_Arrays$__binarySearchImpl__O__I__I__O__ju_Comparator__ju_internal_GenericArrayOps$ArrayOps__I(this, a, 0, $n(a).u.length, key, $m_ju_internal_GenericArrayOps$IntArrayOps$(), $m_ju_internal_GenericArrayOps$IntArrayOps$());
});
function $as_ju_Arrays$(obj) {
  return (((obj instanceof $c_ju_Arrays$) || (obj === null)) ? obj : $throwClassCastException(obj, "java.util.Arrays$"));
}
function $isArrayOf_ju_Arrays$(obj, depth) {
  return (!(!(((obj && obj.$classData) && (obj.$classData.arrayDepth === depth)) && obj.$classData.arrayBase.ancestors.ju_Arrays$)));
}
function $asArrayOf_ju_Arrays$(obj, depth) {
  return (($isArrayOf_ju_Arrays$(obj, depth) || (obj === null)) ? obj : $throwArrayCastException(obj, "Ljava.util.Arrays$;", depth));
}
var $d_ju_Arrays$ = new $TypeData().initClass($c_ju_Arrays$, "java.util.Arrays$", ({
  ju_Arrays$: 1
}));
var $n_ju_Arrays$;
function $m_ju_Arrays$() {
  if ((!$n_ju_Arrays$)) {
    $n_ju_Arrays$ = new $c_ju_Arrays$();
  }
  return $n_ju_Arrays$;
}
function $f_ju_Comparator__$init$__V($thiz) {
}
/** @constructor */
function $c_ju_Objects$() {
  $ct_O__(this);
  $n_ju_Objects$ = this;
}
$c_ju_Objects$.prototype = new $h_O();
$c_ju_Objects$.prototype.constructor = $c_ju_Objects$;
/** @constructor */
function $h_ju_Objects$() {
}
$h_ju_Objects$.prototype = $c_ju_Objects$.prototype;
$c_ju_Objects$.prototype.requireNonNull__O__O = (function(obj) {
  $dp_getClass__jl_Class($n(obj));
  return obj;
});
var $d_ju_Objects$ = new $TypeData().initClass($c_ju_Objects$, "java.util.Objects$", ({
  ju_Objects$: 1
}));
var $n_ju_Objects$;
function $m_ju_Objects$() {
  if ((!$n_ju_Objects$)) {
    $n_ju_Objects$ = new $c_ju_Objects$();
  }
  return $n_ju_Objects$;
}
function $s_RTLong__remainderUnsigned__I__I__I__I__J(alo, ahi, blo, bhi) {
  return $n($m_RTLong$()).remainderUnsigned__I__I__I__I__J(alo, ahi, blo, bhi);
}
function $s_RTLong__remainder__I__I__I__I__J(alo, ahi, blo, bhi) {
  return $n($m_RTLong$()).remainder__I__I__I__I__J(alo, ahi, blo, bhi);
}
function $s_RTLong__divideUnsigned__I__I__I__I__J(alo, ahi, blo, bhi) {
  return $n($m_RTLong$()).divideUnsigned__I__I__I__I__J(alo, ahi, blo, bhi);
}
function $s_RTLong__divide__I__I__I__I__J(alo, ahi, blo, bhi) {
  return $n($m_RTLong$()).divide__I__I__I__I__J(alo, ahi, blo, bhi);
}
function $s_RTLong__fromDoubleBits__D__O__J(value, fpBitsDataView) {
  return $n($m_RTLong$()).fromDoubleBits__D__O__J(value, fpBitsDataView);
}
function $s_RTLong__fromDouble__D__J(value) {
  return $n($m_RTLong$()).fromDouble__D__J(value);
}
function $s_RTLong__fromUnsignedInt__I__J(value) {
  return $n($m_RTLong$()).fromUnsignedInt__I__J(value);
}
function $s_RTLong__fromInt__I__J(value) {
  return $n($m_RTLong$()).fromInt__I__J(value);
}
function $s_RTLong__clz__I__I__I(lo, hi) {
  return $n($m_RTLong$()).clz__I__I__I(lo, hi);
}
function $s_RTLong__toFloat__I__I__F(lo, hi) {
  return $n($m_RTLong$()).toFloat__I__I__F(lo, hi);
}
function $s_RTLong__toDouble__I__I__D(lo, hi) {
  return $n($m_RTLong$()).toDouble__I__I__D(lo, hi);
}
function $s_RTLong__toInt__I__I__I(lo, hi) {
  return $n($m_RTLong$()).toInt__I__I__I(lo, hi);
}
function $s_RTLong__toString__I__I__T(lo, hi) {
  return $n($m_RTLong$()).toString__I__I__T(lo, hi);
}
function $s_RTLong__bitsToDouble__I__I__O__D(lo, hi, fpBitsDataView) {
  return $n($m_RTLong$()).bitsToDouble__I__I__O__D(lo, hi, fpBitsDataView);
}
function $s_RTLong__mul__I__I__I__I__J(alo, ahi, blo, bhi) {
  return $n($m_RTLong$()).mul__I__I__I__I__J(alo, ahi, blo, bhi);
}
function $s_RTLong__sub__I__I__I__I__J(alo, ahi, blo, bhi) {
  return $n($m_RTLong$()).sub__I__I__I__I__J(alo, ahi, blo, bhi);
}
function $s_RTLong__add__I__I__I__I__J(alo, ahi, blo, bhi) {
  return $n($m_RTLong$()).add__I__I__I__I__J(alo, ahi, blo, bhi);
}
function $s_RTLong__sar__I__I__I__J(lo, hi, n) {
  return $n($m_RTLong$()).sar__I__I__I__J(lo, hi, n);
}
function $s_RTLong__shr__I__I__I__J(lo, hi, n) {
  return $n($m_RTLong$()).shr__I__I__I__J(lo, hi, n);
}
function $s_RTLong__shl__I__I__I__J(lo, hi, n) {
  return $n($m_RTLong$()).shl__I__I__I__J(lo, hi, n);
}
function $s_RTLong__xor__I__I__I__I__J(alo, ahi, blo, bhi) {
  return $n($m_RTLong$()).xor__I__I__I__I__J(alo, ahi, blo, bhi);
}
function $s_RTLong__and__I__I__I__I__J(alo, ahi, blo, bhi) {
  return $n($m_RTLong$()).and__I__I__I__I__J(alo, ahi, blo, bhi);
}
function $s_RTLong__or__I__I__I__I__J(alo, ahi, blo, bhi) {
  return $n($m_RTLong$()).or__I__I__I__I__J(alo, ahi, blo, bhi);
}
function $s_RTLong__geu__I__I__I__I__Z(alo, ahi, blo, bhi) {
  return $n($m_RTLong$()).geu__I__I__I__I__Z(alo, ahi, blo, bhi);
}
function $s_RTLong__gtu__I__I__I__I__Z(alo, ahi, blo, bhi) {
  return $n($m_RTLong$()).gtu__I__I__I__I__Z(alo, ahi, blo, bhi);
}
function $s_RTLong__leu__I__I__I__I__Z(alo, ahi, blo, bhi) {
  return $n($m_RTLong$()).leu__I__I__I__I__Z(alo, ahi, blo, bhi);
}
function $s_RTLong__ltu__I__I__I__I__Z(alo, ahi, blo, bhi) {
  return $n($m_RTLong$()).ltu__I__I__I__I__Z(alo, ahi, blo, bhi);
}
function $s_RTLong__ge__I__I__I__I__Z(alo, ahi, blo, bhi) {
  return $n($m_RTLong$()).ge__I__I__I__I__Z(alo, ahi, blo, bhi);
}
function $s_RTLong__gt__I__I__I__I__Z(alo, ahi, blo, bhi) {
  return $n($m_RTLong$()).gt__I__I__I__I__Z(alo, ahi, blo, bhi);
}
function $s_RTLong__le__I__I__I__I__Z(alo, ahi, blo, bhi) {
  return $n($m_RTLong$()).le__I__I__I__I__Z(alo, ahi, blo, bhi);
}
function $s_RTLong__lt__I__I__I__I__Z(alo, ahi, blo, bhi) {
  return $n($m_RTLong$()).lt__I__I__I__I__Z(alo, ahi, blo, bhi);
}
function $s_RTLong__notEquals__I__I__I__I__Z(alo, ahi, blo, bhi) {
  return $n($m_RTLong$()).notEquals__I__I__I__I__Z(alo, ahi, blo, bhi);
}
function $s_RTLong__equals__I__I__I__I__Z(alo, ahi, blo, bhi) {
  return $n($m_RTLong$()).equals__I__I__I__I__Z(alo, ahi, blo, bhi);
}
function $p_RTLong$__toUnsignedStringLarge__I__I__T($thiz, lo, hi) {
  var d = 1000000000;
  var mHat = ((1.0 / d) + 2.6469779601696886E-23);
  var aHat = $thiz.unsignedToDoubleApprox__I__I__D(lo, hi);
  var qHat = $uD(Math.floor((aHat * mHat)));
  var rHat = ((lo - Math.imul(d, $thiz.unsignedSafeDoubleLo__D__I(qHat))) | 0);
  if ((rHat < 0)) {
    qHat = (qHat - 1.0);
    rHat = ((rHat + d) | 0);
  }
  var remStr = $f_jl_Integer__toString__T(rHat);
  return ((("" + $f_jl_Double__toString__T(qHat)) + $thiz.org$scalajs$linker$runtime$RuntimeLong$$substring__T__I__T("000000000", $f_T__length__I($n(remStr)))) + remStr);
}
function $p_RTLong$__unsignedDivModHelper__I__I__I__I__Z__Z__J($thiz, alo, ahi, blo, bhi, askQuotient, forSigned) {
  if ($thiz.bothZero__I__I__Z(bhi, (blo & (-2097152)))) {
    if (askQuotient) {
      var quotHi = $s_jl_Integer__divideUnsigned__I__I__I(ahi, blo);
      var k = ((ahi - Math.imul(blo, quotHi)) | 0);
      var quotLo = $thiz.rawToInt__D__I(($thiz.asSafeDouble__I__I__D(alo, k) / blo));
      return $thiz.pack__I__I__J(quotLo, quotHi);
    } else {
      var k$2 = $s_jl_Integer__remainderUnsigned__I__I__I(ahi, blo);
      var quotLo$2 = $thiz.rawToInt__D__I(($thiz.asSafeDouble__I__I__D(alo, k$2) / blo));
      var remLo = ((alo - Math.imul(blo, quotLo$2)) | 0);
      return $thiz.pack__I__I__J(remLo, 0);
    }
  } else if ((forSigned || (bhi >= 0))) {
    var $x_1 = $thiz.pack__I__I__J(alo, ahi);
    var a_$_lo = $x_1.l;
    var a_$_hi = $x_1.h;
    var $x_2 = $thiz.pack__I__I__J(blo, bhi);
    var b_$_lo = $x_2.l;
    var b_$_hi = $x_2.h;
    var aHat = $thiz.unsignedToDoubleApprox__I__I__D(alo, ahi);
    var bHat = $thiz.unsignedToDoubleApprox__I__I__D(blo, bhi);
    var $x_3 = $thiz.fromUnsignedSafeDouble__D__J(((aHat / bHat) + 0.00390625));
    var qHat_$_lo = $x_3.l;
    var qHat_$_hi = $x_3.h;
    var $x_5 = $s_RTLong__mul__I__I__I__I__J(b_$_lo, b_$_hi, qHat_$_lo, qHat_$_hi);
    var $x_4 = $s_RTLong__sub__I__I__I__I__J(a_$_lo, a_$_hi, $x_5.l, $x_5.h);
    var rHat_$_lo = $x_4.l;
    var rHat_$_hi = $x_4.h;
    if ($s_RTLong__lt__I__I__I__I__Z(rHat_$_lo, rHat_$_hi, 0, 0)) {
      if (askQuotient) {
        return $s_RTLong__sub__I__I__I__I__J(qHat_$_lo, qHat_$_hi, 1, 0);
      } else {
        return $s_RTLong__add__I__I__I__I__J(rHat_$_lo, rHat_$_hi, b_$_lo, b_$_hi);
      }
    } else if (askQuotient) {
      return $bL(qHat_$_lo, qHat_$_hi);
    } else {
      return $bL(rHat_$_lo, rHat_$_hi);
    }
  } else {
    var $x_7 = $thiz.pack__I__I__J(alo, ahi);
    var $x_6 = $thiz.pack__I__I__J(blo, bhi);
    return $thiz.org$scalajs$linker$runtime$RuntimeLong$$divModHuge__J__J__Z__J($x_7.l, $x_7.h, $x_6.l, $x_6.h, askQuotient);
  }
}
/** @constructor */
function $c_RTLong$() {
  $ct_O__(this);
  $n_RTLong$ = this;
}
$c_RTLong$.prototype = new $h_O();
$c_RTLong$.prototype.constructor = $c_RTLong$;
/** @constructor */
function $h_RTLong$() {
}
$h_RTLong$.prototype = $c_RTLong$.prototype;
$c_RTLong$.prototype.pack__I__I__J = (function(lo, hi) {
  return $bL(lo, hi);
});
$c_RTLong$.prototype.equals__I__I__I__I__Z = (function(alo, ahi, blo, bhi) {
  return ((alo === blo) && (ahi === bhi));
});
$c_RTLong$.prototype.notEquals__I__I__I__I__Z = (function(alo, ahi, blo, bhi) {
  return (!this.equals__I__I__I__I__Z(alo, ahi, blo, bhi));
});
$c_RTLong$.prototype.lt__I__I__I__I__Z = (function(alo, ahi, blo, bhi) {
  return ((ahi === bhi) ? this.inlineUnsignedInt_$less__I__I__Z(alo, blo) : (ahi < bhi));
});
$c_RTLong$.prototype.le__I__I__I__I__Z = (function(alo, ahi, blo, bhi) {
  return ((ahi === bhi) ? this.inlineUnsignedInt_$less$eq__I__I__Z(alo, blo) : (ahi < bhi));
});
$c_RTLong$.prototype.gt__I__I__I__I__Z = (function(alo, ahi, blo, bhi) {
  return ((ahi === bhi) ? this.inlineUnsignedInt_$greater__I__I__Z(alo, blo) : (ahi > bhi));
});
$c_RTLong$.prototype.ge__I__I__I__I__Z = (function(alo, ahi, blo, bhi) {
  return ((ahi === bhi) ? this.inlineUnsignedInt_$greater$eq__I__I__Z(alo, blo) : (ahi > bhi));
});
$c_RTLong$.prototype.ltu__I__I__I__I__Z = (function(alo, ahi, blo, bhi) {
  return ((ahi === bhi) ? this.inlineUnsignedInt_$less__I__I__Z(alo, blo) : this.inlineUnsignedInt_$less__I__I__Z(ahi, bhi));
});
$c_RTLong$.prototype.leu__I__I__I__I__Z = (function(alo, ahi, blo, bhi) {
  return ((ahi === bhi) ? this.inlineUnsignedInt_$less$eq__I__I__Z(alo, blo) : this.inlineUnsignedInt_$less__I__I__Z(ahi, bhi));
});
$c_RTLong$.prototype.gtu__I__I__I__I__Z = (function(alo, ahi, blo, bhi) {
  return ((ahi === bhi) ? this.inlineUnsignedInt_$greater__I__I__Z(alo, blo) : this.inlineUnsignedInt_$greater__I__I__Z(ahi, bhi));
});
$c_RTLong$.prototype.geu__I__I__I__I__Z = (function(alo, ahi, blo, bhi) {
  return ((ahi === bhi) ? this.inlineUnsignedInt_$greater$eq__I__I__Z(alo, blo) : this.inlineUnsignedInt_$greater__I__I__Z(ahi, bhi));
});
$c_RTLong$.prototype.or__I__I__I__I__J = (function(alo, ahi, blo, bhi) {
  return this.pack__I__I__J((alo | blo), (ahi | bhi));
});
$c_RTLong$.prototype.and__I__I__I__I__J = (function(alo, ahi, blo, bhi) {
  return this.pack__I__I__J((alo & blo), (ahi & bhi));
});
$c_RTLong$.prototype.xor__I__I__I__I__J = (function(alo, ahi, blo, bhi) {
  return this.pack__I__I__J((alo ^ blo), (ahi ^ bhi));
});
$c_RTLong$.prototype.shl__I__I__I__J = (function(lo, hi, n) {
  return this.pack__I__I__J((((n & 32) === 0) ? (lo << n) : 0), (((n & 32) === 0) ? (((((lo >>> 1) | 0) >>> ((31 - n) | 0)) | 0) | (hi << n)) : (lo << n)));
});
$c_RTLong$.prototype.shr__I__I__I__J = (function(lo, hi, n) {
  return this.pack__I__I__J((((n & 32) === 0) ? (((lo >>> n) | 0) | ((hi << 1) << ((31 - n) | 0))) : ((hi >>> n) | 0)), (((n & 32) === 0) ? ((hi >>> n) | 0) : 0));
});
$c_RTLong$.prototype.sar__I__I__I__J = (function(lo, hi, n) {
  return this.pack__I__I__J((((n & 32) === 0) ? (((lo >>> n) | 0) | ((hi << 1) << ((31 - n) | 0))) : (hi >> n)), (((n & 32) === 0) ? (hi >> n) : (hi >> 31)));
});
$c_RTLong$.prototype.add__I__I__I__I__J = (function(alo, ahi, blo, bhi) {
  var lo = ((alo + blo) | 0);
  return this.pack__I__I__J(lo, ((((ahi + bhi) | 0) + (this.inlineUnsignedInt_$less__I__I__Z(lo, alo) ? 1 : 0)) | 0));
});
$c_RTLong$.prototype.sub__I__I__I__I__J = (function(alo, ahi, blo, bhi) {
  var lo = ((alo - blo) | 0);
  return this.pack__I__I__J(lo, ((((ahi - bhi) | 0) - (this.inlineUnsignedInt_$greater__I__I__Z(lo, alo) ? 1 : 0)) | 0));
});
$c_RTLong$.prototype.mul__I__I__I__I__J = (function(alo, ahi, blo, bhi) {
  var a0 = (alo & 65535);
  var a1 = ((alo >>> 16) | 0);
  var b0 = (blo & 65535);
  var b1 = ((blo >>> 16) | 0);
  var a0b0 = Math.imul(a0, b0);
  var a1b0 = Math.imul(a1, b0);
  var a0b1 = Math.imul(a0, b1);
  var lo = ((a0b0 + (((a1b0 + a0b1) | 0) << 16)) | 0);
  var c1part = ((((a0b0 >>> 16) | 0) + a0b1) | 0);
  var hi = ((((((((Math.imul(alo, bhi) + Math.imul(ahi, blo)) | 0) + Math.imul(a1, b1)) | 0) + ((c1part >>> 16) | 0)) | 0) + (((((c1part & 65535) + a1b0) | 0) >>> 16) | 0)) | 0);
  return this.pack__I__I__J(lo, hi);
});
$c_RTLong$.prototype.bitsToDouble__I__I__O__D = (function(lo, hi, fpBitsDataView) {
  fpBitsDataView.setInt32(0, lo, true);
  fpBitsDataView.setInt32(4, hi, true);
  return $uD(fpBitsDataView.getFloat64(0, true));
});
$c_RTLong$.prototype.toString__I__I__T = (function(lo, hi) {
  if (this.isInt32__I__I__Z(lo, hi)) {
    return $f_jl_Integer__toString__T(lo);
  } else if (this.isSignedSafeDouble__I__Z(hi)) {
    return $f_jl_Double__toString__T(this.asSafeDouble__I__I__D(lo, hi));
  } else {
    var $x_1 = this.abs__I__I__J(lo, hi);
    var aAbs_$_lo = $x_1.l;
    var aAbs_$_hi = $x_1.h;
    var $x_2 = $s_RTLong__shr__I__I__I__J(aAbs_$_lo, aAbs_$_hi, 32);
    var s = $p_RTLong$__toUnsignedStringLarge__I__I__T(this, aAbs_$_lo, $s_RTLong__toInt__I__I__I($x_2.l, $x_2.h));
    return ((hi < 0) ? ("-" + s) : s);
  }
});
$c_RTLong$.prototype.toInt__I__I__I = (function(lo, hi) {
  return lo;
});
$c_RTLong$.prototype.toDouble__I__I__D = (function(lo, hi) {
  return this.signedToDoubleApprox__I__I__D(lo, hi);
});
$c_RTLong$.prototype.toFloat__I__I__F = (function(lo, hi) {
  var compressedLo = ((this.isSignedSafeDouble__I__Z(hi) || ((lo & 65535) === 0)) ? lo : ((lo & (~65535)) | 32768));
  return Math.fround(this.signedToDoubleApprox__I__I__D(compressedLo, hi));
});
$c_RTLong$.prototype.clz__I__I__I = (function(lo, hi) {
  return ((hi !== 0) ? $s_jl_Integer__numberOfLeadingZeros__I__I(hi) : ((32 + $s_jl_Integer__numberOfLeadingZeros__I__I(lo)) | 0));
});
$c_RTLong$.prototype.fromInt__I__J = (function(value) {
  return this.pack__I__I__J(value, (value >> 31));
});
$c_RTLong$.prototype.fromUnsignedInt__I__J = (function(value) {
  return this.pack__I__I__J(value, 0);
});
$c_RTLong$.prototype.fromDouble__D__J = (function(value) {
  if ((value < (-9.223372036854776E18))) {
    return $bL(0, (-2147483648));
  } else if ((value >= 9.223372036854776E18)) {
    return $bL((-1), 2147483647);
  } else {
    var rawLo = this.rawToInt__D__I(value);
    var rawHi = this.rawToInt__D__I((value / 4.294967296E9));
    return this.pack__I__I__J(rawLo, (((value < 0) && (rawLo !== 0)) ? ((rawHi - 1) | 0) : rawHi));
  }
});
$c_RTLong$.prototype.fromDoubleBits__D__O__J = (function(value, fpBitsDataView) {
  fpBitsDataView.setFloat64(0, value, true);
  return this.pack__I__I__J($uI(fpBitsDataView.getInt32(0, true)), $uI(fpBitsDataView.getInt32(4, true)));
});
$c_RTLong$.prototype.divide__I__I__I__I__J = (function(alo, ahi, blo, bhi) {
  var $x_1 = this.abs__I__I__J(alo, ahi);
  var aAbs_$_lo = $x_1.l;
  var aAbs_$_hi = $x_1.h;
  var $x_2 = this.abs__I__I__J(blo, bhi);
  var bAbs_$_lo = $x_2.l;
  var bAbs_$_hi = $x_2.h;
  var aAbsLo = aAbs_$_lo;
  var $x_3 = $s_RTLong__shr__I__I__I__J(aAbs_$_lo, aAbs_$_hi, 32);
  var aAbsHi = $s_RTLong__toInt__I__I__I($x_3.l, $x_3.h);
  var bAbsLo = bAbs_$_lo;
  var $x_4 = $s_RTLong__shr__I__I__I__J(bAbs_$_lo, bAbs_$_hi, 32);
  var bAbsHi = $s_RTLong__toInt__I__I__I($x_4.l, $x_4.h);
  var $x_5 = $p_RTLong$__unsignedDivModHelper__I__I__I__I__Z__Z__J(this, aAbsLo, aAbsHi, bAbsLo, bAbsHi, true, true);
  var absR_$_lo = $x_5.l;
  var absR_$_hi = $x_5.h;
  if (((ahi ^ bhi) >= 0)) {
    return $bL(absR_$_lo, absR_$_hi);
  } else {
    return $s_RTLong__sub__I__I__I__I__J(0, 0, absR_$_lo, absR_$_hi);
  }
});
$c_RTLong$.prototype.divideUnsigned__I__I__I__I__J = (function(alo, ahi, blo, bhi) {
  return this.divideUnsignedImpl__I__I__I__I__J(alo, ahi, blo, bhi);
});
$c_RTLong$.prototype.divideUnsignedImpl__I__I__I__I__J = (function(alo, ahi, blo, bhi) {
  return $p_RTLong$__unsignedDivModHelper__I__I__I__I__Z__Z__J(this, alo, ahi, blo, bhi, true, false);
});
$c_RTLong$.prototype.remainder__I__I__I__I__J = (function(alo, ahi, blo, bhi) {
  var $x_1 = this.abs__I__I__J(alo, ahi);
  var aAbs_$_lo = $x_1.l;
  var aAbs_$_hi = $x_1.h;
  var $x_2 = this.abs__I__I__J(blo, bhi);
  var bAbs_$_lo = $x_2.l;
  var bAbs_$_hi = $x_2.h;
  var aAbsLo = aAbs_$_lo;
  var $x_3 = $s_RTLong__shr__I__I__I__J(aAbs_$_lo, aAbs_$_hi, 32);
  var aAbsHi = $s_RTLong__toInt__I__I__I($x_3.l, $x_3.h);
  var bAbsLo = bAbs_$_lo;
  var $x_4 = $s_RTLong__shr__I__I__I__J(bAbs_$_lo, bAbs_$_hi, 32);
  var bAbsHi = $s_RTLong__toInt__I__I__I($x_4.l, $x_4.h);
  var $x_5 = $p_RTLong$__unsignedDivModHelper__I__I__I__I__Z__Z__J(this, aAbsLo, aAbsHi, bAbsLo, bAbsHi, false, true);
  var absR_$_lo = $x_5.l;
  var absR_$_hi = $x_5.h;
  if ((ahi < 0)) {
    return $s_RTLong__sub__I__I__I__I__J(0, 0, absR_$_lo, absR_$_hi);
  } else {
    return $bL(absR_$_lo, absR_$_hi);
  }
});
$c_RTLong$.prototype.remainderUnsigned__I__I__I__I__J = (function(alo, ahi, blo, bhi) {
  return this.remainderUnsignedImpl__I__I__I__I__J(alo, ahi, blo, bhi);
});
$c_RTLong$.prototype.remainderUnsignedImpl__I__I__I__I__J = (function(alo, ahi, blo, bhi) {
  return $p_RTLong$__unsignedDivModHelper__I__I__I__I__Z__Z__J(this, alo, ahi, blo, bhi, false, false);
});
$c_RTLong$.prototype.org$scalajs$linker$runtime$RuntimeLong$$divModHuge__J__J__Z__J = (function(a_$_lo, a_$_hi, b_$_lo, b_$_hi, askQuotient) {
  if (this.ltu__J__J__Z(a_$_lo, a_$_hi, b_$_lo, b_$_hi)) {
    if (askQuotient) {
      return $bL(0, 0);
    } else {
      return $bL(a_$_lo, a_$_hi);
    }
  } else if (askQuotient) {
    return $bL(1, 0);
  } else {
    return $s_RTLong__sub__I__I__I__I__J(a_$_lo, a_$_hi, b_$_lo, b_$_hi);
  }
});
$c_RTLong$.prototype.org$scalajs$linker$runtime$RuntimeLong$$substring__T__I__T = (function(s, start) {
  return $as_T(s.substring(start));
});
$c_RTLong$.prototype.bothZero__I__I__Z = (function(a, b) {
  return ((a | b) === 0);
});
$c_RTLong$.prototype.isInt32__I__I__Z = (function(lo, hi) {
  return (hi === (lo >> 31));
});
$c_RTLong$.prototype.isSignedSafeDouble__I__Z = (function(hi) {
  return (((hi ^ (hi >> 10)) & (-2097152)) === 0);
});
$c_RTLong$.prototype.asSafeDouble__I__I__D = (function(lo, hi) {
  return this.signedToDoubleApprox__I__I__D(lo, hi);
});
$c_RTLong$.prototype.fromUnsignedSafeDouble__D__J = (function(x) {
  return this.pack__I__I__J(this.unsignedSafeDoubleLo__D__I(x), this.unsignedSafeDoubleHi__D__I(x));
});
$c_RTLong$.prototype.unsignedSafeDoubleLo__D__I = (function(x) {
  return this.rawToInt__D__I(x);
});
$c_RTLong$.prototype.unsignedSafeDoubleHi__D__I = (function(x) {
  return this.rawToInt__D__I((x / 4.294967296E9));
});
$c_RTLong$.prototype.unsignedToDoubleApprox__I__I__D = (function(lo, hi) {
  return ((this.uintToDouble__I__D(hi) * 4.294967296E9) + this.uintToDouble__I__D(lo));
});
$c_RTLong$.prototype.signedToDoubleApprox__I__I__D = (function(lo, hi) {
  return ((hi * 4.294967296E9) + this.uintToDouble__I__D(lo));
});
$c_RTLong$.prototype.uintToDouble__I__D = (function(x) {
  return $uD((x >>> 0.0));
});
$c_RTLong$.prototype.rawToInt__D__I = (function(x) {
  return $uI((x | 0.0));
});
$c_RTLong$.prototype.inlineUnsignedInt_$less__I__I__Z = (function(a, b) {
  return ((a >>> 0) < (b >>> 0));
});
$c_RTLong$.prototype.inlineUnsignedInt_$less$eq__I__I__Z = (function(a, b) {
  return ((a >>> 0) <= (b >>> 0));
});
$c_RTLong$.prototype.inlineUnsignedInt_$greater__I__I__Z = (function(a, b) {
  return ((a >>> 0) > (b >>> 0));
});
$c_RTLong$.prototype.inlineUnsignedInt_$greater$eq__I__I__Z = (function(a, b) {
  return ((a >>> 0) >= (b >>> 0));
});
$c_RTLong$.prototype.ltu__J__J__Z = (function(a_$_lo, a_$_hi, b_$_lo, b_$_hi) {
  return $s_RTLong__ltu__I__I__I__I__Z(a_$_lo, a_$_hi, b_$_lo, b_$_hi);
});
$c_RTLong$.prototype.abs__I__I__J = (function(lo, hi) {
  var sign = (hi >> 31);
  var xlo = (lo ^ sign);
  var rlo = ((xlo - sign) | 0);
  var rhi = (((hi ^ sign) + (this.inlineUnsignedInt_$less__I__I__Z(rlo, xlo) ? 1 : 0)) | 0);
  return this.pack__I__I__J(rlo, rhi);
});
var $d_RTLong$ = new $TypeData().initClass($c_RTLong$, "org.scalajs.linker.runtime.RuntimeLong$", ({
  RTLong$: 1
}));
var $n_RTLong$;
function $m_RTLong$() {
  if ((!$n_RTLong$)) {
    $n_RTLong$ = new $c_RTLong$();
  }
  return $n_RTLong$;
}
function $f_F0__toString__T($thiz) {
  return "<function0>";
}
function $f_F0__$init$__V($thiz) {
}
function $is_F0(obj) {
  return (!(!((obj && obj.$classData) && obj.$classData.ancestors.F0)));
}
function $as_F0(obj) {
  return (($is_F0(obj) || (obj === null)) ? obj : $throwClassCastException(obj, "scala.Function0"));
}
function $isArrayOf_F0(obj, depth) {
  return (!(!(((obj && obj.$classData) && (obj.$classData.arrayDepth === depth)) && obj.$classData.arrayBase.ancestors.F0)));
}
function $asArrayOf_F0(obj, depth) {
  return (($isArrayOf_F0(obj, depth) || (obj === null)) ? obj : $throwArrayCastException(obj, "Lscala.Function0;", depth));
}
function $f_F1__toString__T($thiz) {
  return "<function1>";
}
function $f_F1__$init$__V($thiz) {
}
/** @constructor */
function $c_s_Some$() {
  $ct_O__(this);
  $n_s_Some$ = this;
}
$c_s_Some$.prototype = new $h_O();
$c_s_Some$.prototype.constructor = $c_s_Some$;
/** @constructor */
function $h_s_Some$() {
}
$h_s_Some$.prototype = $c_s_Some$.prototype;
$c_s_Some$.prototype.apply__O__s_Some = (function(value) {
  return new $c_s_Some(value);
});
$c_s_Some$.prototype.toString__T = (function() {
  return "Some";
});
var $d_s_Some$ = new $TypeData().initClass($c_s_Some$, "scala.Some$", ({
  s_Some$: 1
}));
var $n_s_Some$;
function $m_s_Some$() {
  if ((!$n_s_Some$)) {
    $n_s_Some$ = new $c_s_Some$();
  }
  return $n_s_Some$;
}
function $f_sc_IterableOnce__$init$__V($thiz) {
}
function $f_sc_IterableOnce__knownSize__I($thiz) {
  return (-1);
}
function $is_sc_IterableOnce(obj) {
  return (!(!((obj && obj.$classData) && obj.$classData.ancestors.sc_IterableOnce)));
}
function $as_sc_IterableOnce(obj) {
  return (($is_sc_IterableOnce(obj) || (obj === null)) ? obj : $throwClassCastException(obj, "scala.collection.IterableOnce"));
}
function $isArrayOf_sc_IterableOnce(obj, depth) {
  return (!(!(((obj && obj.$classData) && (obj.$classData.arrayDepth === depth)) && obj.$classData.arrayBase.ancestors.sc_IterableOnce)));
}
function $asArrayOf_sc_IterableOnce(obj, depth) {
  return (($isArrayOf_sc_IterableOnce(obj, depth) || (obj === null)) ? obj : $throwArrayCastException(obj, "Lscala.collection.IterableOnce;", depth));
}
function $f_sc_IterableOnceOps__$init$__V($thiz) {
}
function $f_sc_IterableOnceOps__exists__F1__Z($thiz, p) {
  var res = false;
  var it = $n($as_sc_IterableOnce($thiz)).iterator__sc_Iterator();
  while (((!res) && $n(it).hasNext__Z())) {
    res = $uZ($n(p).apply__O__O($n(it).next__O()));
  }
  return res;
}
function $f_sc_IterableOnceOps__find__F1__s_Option($thiz, p) {
  var it = $n($as_sc_IterableOnce($thiz)).iterator__sc_Iterator();
  while ($n(it).hasNext__Z()) {
    var a = $n(it).next__O();
    if ($uZ($n(p).apply__O__O(a))) {
      return $n($m_s_Some$()).apply__O__s_Some(a);
    }
  }
  return $m_s_None$();
}
function $f_sc_IterableOnceOps__nonEmpty__Z($thiz) {
  return (!$thiz.isEmpty__Z());
}
function $f_sc_IterableOnceOps__mkString__T__T__T__T($thiz, start, sep, end) {
  return (($n($as_sc_IterableOnce($thiz)).knownSize__I() === 0) ? (("" + start) + end) : $n($thiz.addString__scm_StringBuilder__T__T__T__scm_StringBuilder($ct_scm_StringBuilder__(new $c_scm_StringBuilder()), start, sep, end)).result__T());
}
function $f_sc_IterableOnceOps__addString__scm_StringBuilder__T__T__T__scm_StringBuilder($thiz, b, start, sep, end) {
  var jsb = $n(b).underlying__jl_StringBuilder();
  if (($f_T__length__I($n(start)) !== 0)) {
    $n(jsb).append__T__jl_StringBuilder(start);
  }
  var it = $n($as_sc_IterableOnce($thiz)).iterator__sc_Iterator();
  if ($n(it).hasNext__Z()) {
    $n(jsb).append__O__jl_StringBuilder($n(it).next__O());
    while ($n(it).hasNext__Z()) {
      if (($f_T__length__I($n(sep)) !== 0)) {
        $n(jsb).append__T__jl_StringBuilder(sep);
      }
      $n(jsb).append__O__jl_StringBuilder($n(it).next__O());
    }
  }
  if (($f_T__length__I($n(end)) !== 0)) {
    $n(jsb).append__T__jl_StringBuilder(end);
  }
  return b;
}
/** @constructor */
function $c_sc_StringOps$() {
  this.sc_StringOps$__f_fallback = null;
  $ct_O__(this);
  $n_sc_StringOps$ = this;
  var LF = 10;
  var CR = 13;
  this.sc_StringOps$__f_fallback = new $c_sr_AbstractFunction1_$$Lambda$7afc3dd0acc1681fb022ef921c83979087aaa919(((_$1$2) => {
    var _$1 = _$1$2;
    return $n(this).sc_StringOps$__f_fallback;
  }));
}
$c_sc_StringOps$.prototype = new $h_O();
$c_sc_StringOps$.prototype.constructor = $c_sc_StringOps$;
/** @constructor */
function $h_sc_StringOps$() {
}
$h_sc_StringOps$.prototype = $c_sc_StringOps$.prototype;
$c_sc_StringOps$.prototype.toInt$extension__T__I = (function(this$) {
  return $s_jl_Integer__parseInt__T__I(this$);
});
var $d_sc_StringOps$ = new $TypeData().initClass($c_sc_StringOps$, "scala.collection.StringOps$", ({
  sc_StringOps$: 1
}));
var $n_sc_StringOps$;
function $m_sc_StringOps$() {
  if ((!$n_sc_StringOps$)) {
    $n_sc_StringOps$ = new $c_sc_StringOps$();
  }
  return $n_sc_StringOps$;
}
/** @constructor */
function $c_sci_$colon$colon$() {
  $ct_O__(this);
  $n_sci_$colon$colon$ = this;
}
$c_sci_$colon$colon$.prototype = new $h_O();
$c_sci_$colon$colon$.prototype.constructor = $c_sci_$colon$colon$;
/** @constructor */
function $h_sci_$colon$colon$() {
}
$h_sci_$colon$colon$.prototype = $c_sci_$colon$colon$.prototype;
$c_sci_$colon$colon$.prototype.toString__T = (function() {
  return "::";
});
var $d_sci_$colon$colon$ = new $TypeData().initClass($c_sci_$colon$colon$, "scala.collection.immutable.$colon$colon$", ({
  sci_$colon$colon$: 1
}));
var $n_sci_$colon$colon$;
function $m_sci_$colon$colon$() {
  if ((!$n_sci_$colon$colon$)) {
    $n_sci_$colon$colon$ = new $c_sci_$colon$colon$();
  }
  return $n_sci_$colon$colon$;
}
/** @constructor */
function $c_sci_LazyList$EmptyMarker$() {
  $ct_O__(this);
  $n_sci_LazyList$EmptyMarker$ = this;
}
$c_sci_LazyList$EmptyMarker$.prototype = new $h_O();
$c_sci_LazyList$EmptyMarker$.prototype.constructor = $c_sci_LazyList$EmptyMarker$;
/** @constructor */
function $h_sci_LazyList$EmptyMarker$() {
}
$h_sci_LazyList$EmptyMarker$.prototype = $c_sci_LazyList$EmptyMarker$.prototype;
var $d_sci_LazyList$EmptyMarker$ = new $TypeData().initClass($c_sci_LazyList$EmptyMarker$, "scala.collection.immutable.LazyList$EmptyMarker$", ({
  sci_LazyList$EmptyMarker$: 1
}));
var $n_sci_LazyList$EmptyMarker$;
function $m_sci_LazyList$EmptyMarker$() {
  if ((!$n_sci_LazyList$EmptyMarker$)) {
    $n_sci_LazyList$EmptyMarker$ = new $c_sci_LazyList$EmptyMarker$();
  }
  return $n_sci_LazyList$EmptyMarker$;
}
/** @constructor */
function $c_sci_LazyListBase$() {
  $ct_O__(this);
  $n_sci_LazyListBase$ = this;
}
$c_sci_LazyListBase$.prototype = new $h_O();
$c_sci_LazyListBase$.prototype.constructor = $c_sci_LazyListBase$;
/** @constructor */
function $h_sci_LazyListBase$() {
}
$h_sci_LazyListBase$.prototype = $c_sci_LazyListBase$.prototype;
$c_sci_LazyListBase$.prototype.isCurrentThread__jl_Thread__Z = (function(t) {
  return true;
});
$c_sci_LazyListBase$.prototype.InRace__jl_Thread__sci_LazyListBase$InRace = (function(t) {
  throw $ct_jl_Exception__T__(new $c_jl_Exception(), "unreachable");
});
var $d_sci_LazyListBase$ = new $TypeData().initClass($c_sci_LazyListBase$, "scala.collection.immutable.LazyListBase$", ({
  sci_LazyListBase$: 1
}));
var $n_sci_LazyListBase$;
function $m_sci_LazyListBase$() {
  if ((!$n_sci_LazyListBase$)) {
    $n_sci_LazyListBase$ = new $c_sci_LazyListBase$();
  }
  return $n_sci_LazyListBase$;
}
function $as_sci_LazyListBase$InRace(obj) {
  return ((false || (obj === null)) ? obj : $throwClassCastException(obj, "scala.collection.immutable.LazyListBase$InRace"));
}
function $isArrayOf_sci_LazyListBase$InRace(obj, depth) {
  return (!(!(((obj && obj.$classData) && (obj.$classData.arrayDepth === depth)) && obj.$classData.arrayBase.ancestors.sci_LazyListBase$InRace)));
}
function $asArrayOf_sci_LazyListBase$InRace(obj, depth) {
  return (($isArrayOf_sci_LazyListBase$InRace(obj, depth) || (obj === null)) ? obj : $throwArrayCastException(obj, "Lscala.collection.immutable.LazyListBase$InRace;", depth));
}
/** @constructor */
function $c_sci_LazyListBase$TailUpdater() {
  $ct_O__(this);
}
$c_sci_LazyListBase$TailUpdater.prototype = new $h_O();
$c_sci_LazyListBase$TailUpdater.prototype.constructor = $c_sci_LazyListBase$TailUpdater;
/** @constructor */
function $h_sci_LazyListBase$TailUpdater() {
}
$h_sci_LazyListBase$TailUpdater.prototype = $c_sci_LazyListBase$TailUpdater.prototype;
$c_sci_LazyListBase$TailUpdater.prototype.compareAndSet__sci_LazyListBase__O__O__Z = (function(ll, expected, value) {
  return (Object.is($n(ll).scala$collection$immutable$LazyListBase$$_tail__O(), expected) && ($n(ll).scala$collection$immutable$LazyListBase$$_tail_$eq__O__V(value), true));
});
$c_sci_LazyListBase$TailUpdater.prototype.getAndSet__sci_LazyListBase__O__O = (function(ll, value) {
  var old = $n(ll).scala$collection$immutable$LazyListBase$$_tail__O();
  $n(ll).scala$collection$immutable$LazyListBase$$_tail_$eq__O__V(value);
  return old;
});
var $d_sci_LazyListBase$TailUpdater = new $TypeData().initClass($c_sci_LazyListBase$TailUpdater, "scala.collection.immutable.LazyListBase$TailUpdater", ({
  sci_LazyListBase$TailUpdater: 1
}));
/** @constructor */
function $c_sci_VectorInline$() {
  $ct_O__(this);
  $n_sci_VectorInline$ = this;
}
$c_sci_VectorInline$.prototype = new $h_O();
$c_sci_VectorInline$.prototype.constructor = $c_sci_VectorInline$;
/** @constructor */
function $h_sci_VectorInline$() {
}
$h_sci_VectorInline$.prototype = $c_sci_VectorInline$.prototype;
$c_sci_VectorInline$.prototype.vectorSliceDim__I__I__I = (function(count, idx) {
  var c = ((count / 2) | 0);
  return ((((c + 1) | 0) - $s_jl_Math__abs__I__I(((idx - c) | 0))) | 0);
});
var $d_sci_VectorInline$ = new $TypeData().initClass($c_sci_VectorInline$, "scala.collection.immutable.VectorInline$", ({
  sci_VectorInline$: 1
}));
var $n_sci_VectorInline$;
function $m_sci_VectorInline$() {
  if ((!$n_sci_VectorInline$)) {
    $n_sci_VectorInline$ = new $c_sci_VectorInline$();
  }
  return $n_sci_VectorInline$;
}
/** @constructor */
function $c_sci_VectorStatics$() {
  this.sci_VectorStatics$__f_empty1 = null;
  this.sci_VectorStatics$__f_empty2 = null;
  this.sci_VectorStatics$__f_empty3 = null;
  this.sci_VectorStatics$__f_empty4 = null;
  this.sci_VectorStatics$__f_empty5 = null;
  this.sci_VectorStatics$__f_empty6 = null;
  $ct_O__(this);
  $n_sci_VectorStatics$ = this;
  this.sci_VectorStatics$__f_empty1 = $asArrayOf_O(new $ac_O(0), 1);
  this.sci_VectorStatics$__f_empty2 = $asArrayOf_O(new ($d_O.getArrayOf().getArrayOf().constr)(0), 2);
  this.sci_VectorStatics$__f_empty3 = $asArrayOf_O(new ($d_O.getArrayOf().getArrayOf().getArrayOf().constr)(0), 3);
  this.sci_VectorStatics$__f_empty4 = $asArrayOf_O(new ($d_O.getArrayOf().getArrayOf().getArrayOf().getArrayOf().constr)(0), 4);
  this.sci_VectorStatics$__f_empty5 = $asArrayOf_O(new ($d_O.getArrayOf().getArrayOf().getArrayOf().getArrayOf().getArrayOf().constr)(0), 5);
  this.sci_VectorStatics$__f_empty6 = $asArrayOf_O(new ($d_O.getArrayOf().getArrayOf().getArrayOf().getArrayOf().getArrayOf().getArrayOf().constr)(0), 6);
}
$c_sci_VectorStatics$.prototype = new $h_O();
$c_sci_VectorStatics$.prototype.constructor = $c_sci_VectorStatics$;
/** @constructor */
function $h_sci_VectorStatics$() {
}
$h_sci_VectorStatics$.prototype = $c_sci_VectorStatics$.prototype;
$c_sci_VectorStatics$.prototype.empty1__AO = (function() {
  return this.sci_VectorStatics$__f_empty1;
});
var $d_sci_VectorStatics$ = new $TypeData().initClass($c_sci_VectorStatics$, "scala.collection.immutable.VectorStatics$", ({
  sci_VectorStatics$: 1
}));
var $n_sci_VectorStatics$;
function $m_sci_VectorStatics$() {
  if ((!$n_sci_VectorStatics$)) {
    $n_sci_VectorStatics$ = new $c_sci_VectorStatics$();
  }
  return $n_sci_VectorStatics$;
}
/** @constructor */
function $c_scm_StringBuilder$() {
  $ct_O__(this);
  $n_scm_StringBuilder$ = this;
}
$c_scm_StringBuilder$.prototype = new $h_O();
$c_scm_StringBuilder$.prototype.constructor = $c_scm_StringBuilder$;
/** @constructor */
function $h_scm_StringBuilder$() {
}
$h_scm_StringBuilder$.prototype = $c_scm_StringBuilder$.prototype;
var $d_scm_StringBuilder$ = new $TypeData().initClass($c_scm_StringBuilder$, "scala.collection.mutable.StringBuilder$", ({
  scm_StringBuilder$: 1
}));
var $n_scm_StringBuilder$;
function $m_scm_StringBuilder$() {
  if ((!$n_scm_StringBuilder$)) {
    $n_scm_StringBuilder$ = new $c_scm_StringBuilder$();
  }
  return $n_scm_StringBuilder$;
}
/** @constructor */
function $c_sc_package$$colon$plus$() {
  $ct_O__(this);
  $n_sc_package$$colon$plus$ = this;
}
$c_sc_package$$colon$plus$.prototype = new $h_O();
$c_sc_package$$colon$plus$.prototype.constructor = $c_sc_package$$colon$plus$;
/** @constructor */
function $h_sc_package$$colon$plus$() {
}
$h_sc_package$$colon$plus$.prototype = $c_sc_package$$colon$plus$.prototype;
var $d_sc_package$$colon$plus$ = new $TypeData().initClass($c_sc_package$$colon$plus$, "scala.collection.package$$colon$plus$", ({
  sc_package$$colon$plus$: 1
}));
var $n_sc_package$$colon$plus$;
function $m_sc_package$$colon$plus$() {
  if ((!$n_sc_package$$colon$plus$)) {
    $n_sc_package$$colon$plus$ = new $c_sc_package$$colon$plus$();
  }
  return $n_sc_package$$colon$plus$;
}
/** @constructor */
function $c_sc_package$$plus$colon$() {
  $ct_O__(this);
  $n_sc_package$$plus$colon$ = this;
}
$c_sc_package$$plus$colon$.prototype = new $h_O();
$c_sc_package$$plus$colon$.prototype.constructor = $c_sc_package$$plus$colon$;
/** @constructor */
function $h_sc_package$$plus$colon$() {
}
$h_sc_package$$plus$colon$.prototype = $c_sc_package$$plus$colon$.prototype;
var $d_sc_package$$plus$colon$ = new $TypeData().initClass($c_sc_package$$plus$colon$, "scala.collection.package$$plus$colon$", ({
  sc_package$$plus$colon$: 1
}));
var $n_sc_package$$plus$colon$;
function $m_sc_package$$plus$colon$() {
  if ((!$n_sc_package$$plus$colon$)) {
    $n_sc_package$$plus$colon$ = new $c_sc_package$$plus$colon$();
  }
  return $n_sc_package$$plus$colon$;
}
/** @constructor */
function $c_s_math_Fractional$() {
  $ct_O__(this);
  $n_s_math_Fractional$ = this;
}
$c_s_math_Fractional$.prototype = new $h_O();
$c_s_math_Fractional$.prototype.constructor = $c_s_math_Fractional$;
/** @constructor */
function $h_s_math_Fractional$() {
}
$h_s_math_Fractional$.prototype = $c_s_math_Fractional$.prototype;
var $d_s_math_Fractional$ = new $TypeData().initClass($c_s_math_Fractional$, "scala.math.Fractional$", ({
  s_math_Fractional$: 1
}));
var $n_s_math_Fractional$;
function $m_s_math_Fractional$() {
  if ((!$n_s_math_Fractional$)) {
    $n_s_math_Fractional$ = new $c_s_math_Fractional$();
  }
  return $n_s_math_Fractional$;
}
/** @constructor */
function $c_s_math_Integral$() {
  $ct_O__(this);
  $n_s_math_Integral$ = this;
}
$c_s_math_Integral$.prototype = new $h_O();
$c_s_math_Integral$.prototype.constructor = $c_s_math_Integral$;
/** @constructor */
function $h_s_math_Integral$() {
}
$h_s_math_Integral$.prototype = $c_s_math_Integral$.prototype;
var $d_s_math_Integral$ = new $TypeData().initClass($c_s_math_Integral$, "scala.math.Integral$", ({
  s_math_Integral$: 1
}));
var $n_s_math_Integral$;
function $m_s_math_Integral$() {
  if ((!$n_s_math_Integral$)) {
    $n_s_math_Integral$ = new $c_s_math_Integral$();
  }
  return $n_s_math_Integral$;
}
function $f_s_math_LowPriorityEquiv__$init$__V($thiz) {
}
function $f_s_math_LowPriorityOrderingImplicits__$init$__V($thiz) {
}
/** @constructor */
function $c_s_math_Numeric$() {
  $ct_O__(this);
  $n_s_math_Numeric$ = this;
}
$c_s_math_Numeric$.prototype = new $h_O();
$c_s_math_Numeric$.prototype.constructor = $c_s_math_Numeric$;
/** @constructor */
function $h_s_math_Numeric$() {
}
$h_s_math_Numeric$.prototype = $c_s_math_Numeric$.prototype;
var $d_s_math_Numeric$ = new $TypeData().initClass($c_s_math_Numeric$, "scala.math.Numeric$", ({
  s_math_Numeric$: 1
}));
var $n_s_math_Numeric$;
function $m_s_math_Numeric$() {
  if ((!$n_s_math_Numeric$)) {
    $n_s_math_Numeric$ = new $c_s_math_Numeric$();
  }
  return $n_s_math_Numeric$;
}
/** @constructor */
function $c_s_math_Ordered$() {
  $ct_O__(this);
  $n_s_math_Ordered$ = this;
}
$c_s_math_Ordered$.prototype = new $h_O();
$c_s_math_Ordered$.prototype.constructor = $c_s_math_Ordered$;
/** @constructor */
function $h_s_math_Ordered$() {
}
$h_s_math_Ordered$.prototype = $c_s_math_Ordered$.prototype;
var $d_s_math_Ordered$ = new $TypeData().initClass($c_s_math_Ordered$, "scala.math.Ordered$", ({
  s_math_Ordered$: 1
}));
var $n_s_math_Ordered$;
function $m_s_math_Ordered$() {
  if ((!$n_s_math_Ordered$)) {
    $n_s_math_Ordered$ = new $c_s_math_Ordered$();
  }
  return $n_s_math_Ordered$;
}
/** @constructor */
function $c_s_package$() {
  this.s_package$__f_AnyRef = null;
  this.s_package$__f_Traversable = null;
  this.s_package$__f_Iterable = null;
  this.s_package$__f_Seq = null;
  this.s_package$__f_IndexedSeq = null;
  this.s_package$__f_Iterator = null;
  this.s_package$__f_List = null;
  this.s_package$__f_Nil = null;
  this.s_package$__f_$colon$colon = null;
  this.s_package$__f_$plus$colon = null;
  this.s_package$__f_$colon$plus = null;
  this.s_package$__f_Stream = null;
  this.s_package$__f_LazyList = null;
  this.s_package$__f_Vector = null;
  this.s_package$__f_StringBuilder = null;
  this.s_package$__f_Range = null;
  this.s_package$__f_Equiv = null;
  this.s_package$__f_Fractional = null;
  this.s_package$__f_Integral = null;
  this.s_package$__f_Numeric = null;
  this.s_package$__f_Ordered = null;
  this.s_package$__f_Ordering = null;
  this.s_package$__f_Either = null;
  this.s_package$__f_Left = null;
  this.s_package$__f_Right = null;
  $ct_O__(this);
  $n_s_package$ = this;
  this.s_package$__f_AnyRef = new $c_s_package$$anon$1();
  this.s_package$__f_Traversable = $m_sc_Iterable$();
  this.s_package$__f_Iterable = $m_sc_Iterable$();
  this.s_package$__f_Seq = $m_sci_Seq$();
  this.s_package$__f_IndexedSeq = $m_sci_IndexedSeq$();
  this.s_package$__f_Iterator = $m_sc_Iterator$();
  this.s_package$__f_List = $m_sci_List$();
  this.s_package$__f_Nil = $m_sci_Nil$();
  this.s_package$__f_$colon$colon = $m_sci_$colon$colon$();
  this.s_package$__f_$plus$colon = $m_sc_package$$plus$colon$();
  this.s_package$__f_$colon$plus = $m_sc_package$$colon$plus$();
  this.s_package$__f_Stream = $m_sci_Stream$();
  this.s_package$__f_LazyList = $m_sci_LazyList$();
  this.s_package$__f_Vector = $m_sci_Vector$();
  this.s_package$__f_StringBuilder = $m_scm_StringBuilder$();
  this.s_package$__f_Range = $m_sci_Range$();
  this.s_package$__f_Equiv = $m_s_math_Equiv$();
  this.s_package$__f_Fractional = $m_s_math_Fractional$();
  this.s_package$__f_Integral = $m_s_math_Integral$();
  this.s_package$__f_Numeric = $m_s_math_Numeric$();
  this.s_package$__f_Ordered = $m_s_math_Ordered$();
  this.s_package$__f_Ordering = $m_s_math_Ordering$();
  this.s_package$__f_Either = $m_s_util_Either$();
  this.s_package$__f_Left = $m_s_util_Left$();
  this.s_package$__f_Right = $m_s_util_Right$();
}
$c_s_package$.prototype = new $h_O();
$c_s_package$.prototype.constructor = $c_s_package$;
/** @constructor */
function $h_s_package$() {
}
$h_s_package$.prototype = $c_s_package$.prototype;
$c_s_package$.prototype.Nil__sci_Nil$ = (function() {
  return this.s_package$__f_Nil;
});
$c_s_package$.prototype.Range__sci_Range$ = (function() {
  return this.s_package$__f_Range;
});
var $d_s_package$ = new $TypeData().initClass($c_s_package$, "scala.package$", ({
  s_package$: 1
}));
var $n_s_package$;
function $m_s_package$() {
  if ((!$n_s_package$)) {
    $n_s_package$ = new $c_s_package$();
  }
  return $n_s_package$;
}
var $d_sr_Null$ = new $TypeData().initClass(0, "scala.runtime.Null$", ({
  sr_Null$: 1
}));
/** @constructor */
function $c_sr_Scala3RunTime$() {
  $ct_O__(this);
  $n_sr_Scala3RunTime$ = this;
}
$c_sr_Scala3RunTime$.prototype = new $h_O();
$c_sr_Scala3RunTime$.prototype.constructor = $c_sr_Scala3RunTime$;
/** @constructor */
function $h_sr_Scala3RunTime$() {
}
$h_sr_Scala3RunTime$.prototype = $c_sr_Scala3RunTime$.prototype;
$c_sr_Scala3RunTime$.prototype.nnFail__E = (function() {
  throw $ct_jl_NullPointerException__T__(new $c_jl_NullPointerException(), "tried to cast away nullability, but value is null");
});
var $d_sr_Scala3RunTime$ = new $TypeData().initClass($c_sr_Scala3RunTime$, "scala.runtime.Scala3RunTime$", ({
  sr_Scala3RunTime$: 1
}));
var $n_sr_Scala3RunTime$;
function $m_sr_Scala3RunTime$() {
  if ((!$n_sr_Scala3RunTime$)) {
    $n_sr_Scala3RunTime$ = new $c_sr_Scala3RunTime$();
  }
  return $n_sr_Scala3RunTime$;
}
/** @constructor */
function $c_sr_ScalaRunTime$() {
  $ct_O__(this);
  $n_sr_ScalaRunTime$ = this;
}
$c_sr_ScalaRunTime$.prototype = new $h_O();
$c_sr_ScalaRunTime$.prototype.constructor = $c_sr_ScalaRunTime$;
/** @constructor */
function $h_sr_ScalaRunTime$() {
}
$h_sr_ScalaRunTime$.prototype = $c_sr_ScalaRunTime$.prototype;
$c_sr_ScalaRunTime$.prototype.anyClass__O__jl_Class = (function(x) {
  return ((x === null) ? $d_sr_Null$.getClassOf() : $dp_getClass__jl_Class($n(x)));
});
$c_sr_ScalaRunTime$.prototype._toString__s_Product__T = (function(x) {
  return $n($n(x).productIterator__sc_Iterator()).mkString__T__T__T__T(($n(x).productPrefix__T() + "("), ",", ")");
});
$c_sr_ScalaRunTime$.prototype.typedProductIterator__s_Product__sc_Iterator = (function(x) {
  return new $c_sr_ScalaRunTime$$anon$1(x);
});
var $d_sr_ScalaRunTime$ = new $TypeData().initClass($c_sr_ScalaRunTime$, "scala.runtime.ScalaRunTime$", ({
  sr_ScalaRunTime$: 1
}));
var $n_sr_ScalaRunTime$;
function $m_sr_ScalaRunTime$() {
  if ((!$n_sr_ScalaRunTime$)) {
    $n_sr_ScalaRunTime$ = new $c_sr_ScalaRunTime$();
  }
  return $n_sr_ScalaRunTime$;
}
function $s_sr_Statics__ioobe__I__O(n) {
  return $n($m_sr_Statics$()).ioobe__I__O(n);
}
function $s_sr_Statics__pfMarker__O() {
  return $n($m_sr_Statics$()).pfMarker__O();
}
function $s_sr_Statics__anyHash__O__I(x) {
  return $n($m_sr_Statics$()).anyHash__O__I(x);
}
/** @constructor */
function $c_sr_Statics$() {
  $ct_O__(this);
  $n_sr_Statics$ = this;
}
$c_sr_Statics$.prototype = new $h_O();
$c_sr_Statics$.prototype.constructor = $c_sr_Statics$;
/** @constructor */
function $h_sr_Statics$() {
}
$h_sr_Statics$.prototype = $c_sr_Statics$.prototype;
$c_sr_Statics$.prototype.longHash__J__I = (function(lv_$_lo, lv_$_hi) {
  var lo = lv_$_lo;
  var $x_1 = $s_RTLong__shr__I__I__I__J(lv_$_lo, lv_$_hi, 32);
  var hi = $s_RTLong__toInt__I__I__I($x_1.l, $x_1.h);
  return ((hi === (lo >> 31)) ? lo : (lo ^ hi));
});
$c_sr_Statics$.prototype.doubleHash__D__I = (function(dv) {
  var iv = $doubleToInt(dv);
  if ((iv === dv)) {
    return iv;
  } else {
    var $x_1 = $s_RTLong__fromDouble__D__J(dv);
    var lv_$_lo = $x_1.l;
    var lv_$_hi = $x_1.h;
    return (($s_RTLong__toDouble__I__I__D(lv_$_lo, lv_$_hi) === dv) ? $f_jl_Long__hashCode__I(lv_$_lo, lv_$_hi) : $f_jl_Double__hashCode__I(dv));
  }
});
$c_sr_Statics$.prototype.anyHash__O__I = (function(x) {
  var x1 = x;
  if ((null === x1)) {
    return 0;
  } else if (((typeof x1) === "number")) {
    var x3 = $uD(x1);
    return this.doubleHash__D__I(x3);
  } else if ((x1 instanceof $Long)) {
    var $x_1 = $uJ(x1);
    var x4_$_lo = $x_1.l;
    var x4_$_hi = $x_1.h;
    return this.longHash__J__I(x4_$_lo, x4_$_hi);
  } else {
    return $dp_hashCode__I($n(x));
  }
});
$c_sr_Statics$.prototype.pfMarker__O = (function() {
  return $m_sr_Statics$PFMarker$();
});
$c_sr_Statics$.prototype.ioobe__I__O = (function(n) {
  throw $ct_jl_IndexOutOfBoundsException__T__(new $c_jl_IndexOutOfBoundsException(), $s_T__valueOf__I__T(n));
});
var $d_sr_Statics$ = new $TypeData().initClass($c_sr_Statics$, "scala.runtime.Statics$", ({
  sr_Statics$: 1
}));
var $n_sr_Statics$;
function $m_sr_Statics$() {
  if ((!$n_sr_Statics$)) {
    $n_sr_Statics$ = new $c_sr_Statics$();
  }
  return $n_sr_Statics$;
}
/** @constructor */
function $c_sr_Statics$PFMarker$() {
  $ct_O__(this);
  $n_sr_Statics$PFMarker$ = this;
}
$c_sr_Statics$PFMarker$.prototype = new $h_O();
$c_sr_Statics$PFMarker$.prototype.constructor = $c_sr_Statics$PFMarker$;
/** @constructor */
function $h_sr_Statics$PFMarker$() {
}
$h_sr_Statics$PFMarker$.prototype = $c_sr_Statics$PFMarker$.prototype;
var $d_sr_Statics$PFMarker$ = new $TypeData().initClass($c_sr_Statics$PFMarker$, "scala.runtime.Statics$PFMarker$", ({
  sr_Statics$PFMarker$: 1
}));
var $n_sr_Statics$PFMarker$;
function $m_sr_Statics$PFMarker$() {
  if ((!$n_sr_Statics$PFMarker$)) {
    $n_sr_Statics$PFMarker$ = new $c_sr_Statics$PFMarker$();
  }
  return $n_sr_Statics$PFMarker$;
}
/** @constructor */
function $c_s_util_Either$() {
  $ct_O__(this);
  $n_s_util_Either$ = this;
}
$c_s_util_Either$.prototype = new $h_O();
$c_s_util_Either$.prototype.constructor = $c_s_util_Either$;
/** @constructor */
function $h_s_util_Either$() {
}
$h_s_util_Either$.prototype = $c_s_util_Either$.prototype;
var $d_s_util_Either$ = new $TypeData().initClass($c_s_util_Either$, "scala.util.Either$", ({
  s_util_Either$: 1
}));
var $n_s_util_Either$;
function $m_s_util_Either$() {
  if ((!$n_s_util_Either$)) {
    $n_s_util_Either$ = new $c_s_util_Either$();
  }
  return $n_s_util_Either$;
}
/** @constructor */
function $c_s_util_Left$() {
  $ct_O__(this);
  $n_s_util_Left$ = this;
}
$c_s_util_Left$.prototype = new $h_O();
$c_s_util_Left$.prototype.constructor = $c_s_util_Left$;
/** @constructor */
function $h_s_util_Left$() {
}
$h_s_util_Left$.prototype = $c_s_util_Left$.prototype;
$c_s_util_Left$.prototype.toString__T = (function() {
  return "Left";
});
var $d_s_util_Left$ = new $TypeData().initClass($c_s_util_Left$, "scala.util.Left$", ({
  s_util_Left$: 1
}));
var $n_s_util_Left$;
function $m_s_util_Left$() {
  if ((!$n_s_util_Left$)) {
    $n_s_util_Left$ = new $c_s_util_Left$();
  }
  return $n_s_util_Left$;
}
/** @constructor */
function $c_s_util_Right$() {
  $ct_O__(this);
  $n_s_util_Right$ = this;
}
$c_s_util_Right$.prototype = new $h_O();
$c_s_util_Right$.prototype.constructor = $c_s_util_Right$;
/** @constructor */
function $h_s_util_Right$() {
}
$h_s_util_Right$.prototype = $c_s_util_Right$.prototype;
$c_s_util_Right$.prototype.toString__T = (function() {
  return "Right";
});
var $d_s_util_Right$ = new $TypeData().initClass($c_s_util_Right$, "scala.util.Right$", ({
  s_util_Right$: 1
}));
var $n_s_util_Right$;
function $m_s_util_Right$() {
  if ((!$n_s_util_Right$)) {
    $n_s_util_Right$ = new $c_s_util_Right$();
  }
  return $n_s_util_Right$;
}
function $ct_s_util_hashing_MurmurHash3__($thiz) {
  $ct_O__($thiz);
  return $thiz;
}
/** @constructor */
function $c_s_util_hashing_MurmurHash3() {
}
$c_s_util_hashing_MurmurHash3.prototype = new $h_O();
$c_s_util_hashing_MurmurHash3.prototype.constructor = $c_s_util_hashing_MurmurHash3;
/** @constructor */
function $h_s_util_hashing_MurmurHash3() {
}
$h_s_util_hashing_MurmurHash3.prototype = $c_s_util_hashing_MurmurHash3.prototype;
$c_s_util_hashing_MurmurHash3.prototype.mix__I__I__I = (function(hash, data) {
  var h = this.mixLast__I__I__I(hash, data);
  h = $s_jl_Integer__rotateLeft__I__I__I(h, 13);
  return ((Math.imul(h, 5) + (-430675100)) | 0);
});
$c_s_util_hashing_MurmurHash3.prototype.mixLast__I__I__I = (function(hash, data) {
  var k = data;
  k = Math.imul(k, (-862048943));
  k = $s_jl_Integer__rotateLeft__I__I__I(k, 15);
  k = Math.imul(k, 461845907);
  return (hash ^ k);
});
$c_s_util_hashing_MurmurHash3.prototype.finalizeHash__I__I__I = (function(hash, length) {
  return this.scala$util$hashing$MurmurHash3$$avalanche__I__I((hash ^ length));
});
$c_s_util_hashing_MurmurHash3.prototype.scala$util$hashing$MurmurHash3$$avalanche__I__I = (function(hash) {
  var h = hash;
  h = (h ^ ((h >>> 16) | 0));
  h = Math.imul(h, (-2048144789));
  h = (h ^ ((h >>> 13) | 0));
  h = Math.imul(h, (-1028477387));
  h = (h ^ ((h >>> 16) | 0));
  return h;
});
$c_s_util_hashing_MurmurHash3.prototype.productHash__s_Product__I__Z__I = (function(x, seed, ignorePrefix) {
  var arr = $n(x).productArity__I();
  if ((arr === 0)) {
    return ((!ignorePrefix) ? $f_T__hashCode__I($n($n(x).productPrefix__T())) : seed);
  } else {
    var h = seed;
    if ((!ignorePrefix)) {
      h = this.mix__I__I__I(h, $f_T__hashCode__I($n($n(x).productPrefix__T())));
    }
    var i = 0;
    while ((i < arr)) {
      h = this.mix__I__I__I(h, $s_sr_Statics__anyHash__O__I($n(x).productElement__I__O(i)));
      i = ((i + 1) | 0);
    }
    return this.finalizeHash__I__I__I(h, arr);
  }
});
$c_s_util_hashing_MurmurHash3.prototype.unorderedHash__sc_IterableOnce__I__I = (function(xs, seed) {
  var a = 0;
  var b = 0;
  var n = 0;
  var c = 1;
  var iterator = $n(xs).iterator__sc_Iterator();
  while ($n(iterator).hasNext__Z()) {
    var x = $n(iterator).next__O();
    var h = $s_sr_Statics__anyHash__O__I(x);
    a = ((a + h) | 0);
    b = (b ^ h);
    c = Math.imul(c, (h | 1));
    n = ((n + 1) | 0);
  }
  var h$2 = seed;
  h$2 = this.mix__I__I__I(h$2, a);
  h$2 = this.mix__I__I__I(h$2, b);
  h$2 = this.mixLast__I__I__I(h$2, c);
  return this.finalizeHash__I__I__I(h$2, n);
});
$c_s_util_hashing_MurmurHash3.prototype.orderedHash__sc_IterableOnce__I__I = (function(xs, seed) {
  var it = $n(xs).iterator__sc_Iterator();
  var h = seed;
  if ((!$n(it).hasNext__Z())) {
    return this.finalizeHash__I__I__I(h, 0);
  }
  var x0 = $n(it).next__O();
  if ((!$n(it).hasNext__Z())) {
    return this.finalizeHash__I__I__I(this.mix__I__I__I(h, $s_sr_Statics__anyHash__O__I(x0)), 1);
  }
  var x1 = $n(it).next__O();
  var initial = $s_sr_Statics__anyHash__O__I(x0);
  h = this.mix__I__I__I(h, initial);
  var h0 = h;
  var prev = $s_sr_Statics__anyHash__O__I(x1);
  var rangeDiff = ((prev - initial) | 0);
  var i = 2;
  while ($n(it).hasNext__Z()) {
    h = this.mix__I__I__I(h, prev);
    var hash = $s_sr_Statics__anyHash__O__I($n(it).next__O());
    if (((rangeDiff !== ((hash - prev) | 0)) || (rangeDiff === 0))) {
      h = this.mix__I__I__I(h, hash);
      i = ((i + 1) | 0);
      while ($n(it).hasNext__Z()) {
        h = this.mix__I__I__I(h, $s_sr_Statics__anyHash__O__I($n(it).next__O()));
        i = ((i + 1) | 0);
      }
      return this.finalizeHash__I__I__I(h, i);
    }
    prev = hash;
    i = ((i + 1) | 0);
  }
  return this.scala$util$hashing$MurmurHash3$$avalanche__I__I(this.mix__I__I__I(this.mix__I__I__I(h0, rangeDiff), prev));
});
$c_s_util_hashing_MurmurHash3.prototype.rangeHash__I__I__I__I__I = (function(start, step, last, seed) {
  return this.scala$util$hashing$MurmurHash3$$avalanche__I__I(this.mix__I__I__I(this.mix__I__I__I(this.mix__I__I__I(seed, start), step), last));
});
$c_s_util_hashing_MurmurHash3.prototype.indexedSeqHash__sc_IndexedSeq__I__I = (function(a, seed) {
  var h = seed;
  var l = $n(a).length__I();
  var x1 = l;
  switch (x1) {
    case 0: {
      return this.finalizeHash__I__I__I(h, 0);
      break;
    }
    case 1: {
      return this.finalizeHash__I__I__I(this.mix__I__I__I(h, $s_sr_Statics__anyHash__O__I($n(a).apply__I__O(0))), 1);
      break;
    }
    default: {
      var initial = $s_sr_Statics__anyHash__O__I($n(a).apply__I__O(0));
      h = this.mix__I__I__I(h, initial);
      var h0 = h;
      var prev = $s_sr_Statics__anyHash__O__I($n(a).apply__I__O(1));
      var rangeDiff = ((prev - initial) | 0);
      var i = 2;
      while ((i < l)) {
        h = this.mix__I__I__I(h, prev);
        var hash = $s_sr_Statics__anyHash__O__I($n(a).apply__I__O(i));
        if (((rangeDiff !== ((hash - prev) | 0)) || (rangeDiff === 0))) {
          h = this.mix__I__I__I(h, hash);
          i = ((i + 1) | 0);
          while ((i < l)) {
            h = this.mix__I__I__I(h, $s_sr_Statics__anyHash__O__I($n(a).apply__I__O(i)));
            i = ((i + 1) | 0);
          }
          return this.finalizeHash__I__I__I(h, l);
        }
        prev = hash;
        i = ((i + 1) | 0);
      }
      return this.scala$util$hashing$MurmurHash3$$avalanche__I__I(this.mix__I__I__I(this.mix__I__I__I(h0, rangeDiff), prev));
    }
  }
});
$c_s_util_hashing_MurmurHash3.prototype.listHash__sci_List__I__I = (function(xs, seed) {
  var n = 0;
  var h = seed;
  var rangeState = 0;
  var rangeDiff = 0;
  var prev = 0;
  var initial = 0;
  var elems = xs;
  while ((!$n(elems).isEmpty__Z())) {
    var head = $n(elems).head__O();
    var tail = $as_sci_List($n(elems).tail__O());
    var hash = $s_sr_Statics__anyHash__O__I(head);
    h = this.mix__I__I__I(h, hash);
    var x1 = rangeState;
    switch (x1) {
      case 0: {
        initial = hash;
        rangeState = 1;
        break;
      }
      case 1: {
        rangeDiff = ((hash - prev) | 0);
        rangeState = 2;
        break;
      }
      case 2: {
        if (((rangeDiff !== ((hash - prev) | 0)) || (rangeDiff === 0))) {
          rangeState = 3;
        }
        break;
      }
    }
    prev = hash;
    n = ((n + 1) | 0);
    elems = tail;
  }
  return ((rangeState === 2) ? this.rangeHash__I__I__I__I__I(initial, rangeDiff, prev, seed) : this.finalizeHash__I__I__I(h, n));
});
/** @constructor */
function $c_jl_Boolean$() {
  $ct_O__(this);
  $n_jl_Boolean$ = this;
}
$c_jl_Boolean$.prototype = new $h_O();
$c_jl_Boolean$.prototype.constructor = $c_jl_Boolean$;
/** @constructor */
function $h_jl_Boolean$() {
}
$h_jl_Boolean$.prototype = $c_jl_Boolean$.prototype;
$c_jl_Boolean$.prototype.toString__Z__T = (function(b) {
  return ("" + b);
});
var $d_jl_Boolean$ = new $TypeData().initClass($c_jl_Boolean$, "java.lang.Boolean$", ({
  jl_Boolean$: 1,
  Ljava_io_Serializable: 1
}));
var $n_jl_Boolean$;
function $m_jl_Boolean$() {
  if ((!$n_jl_Boolean$)) {
    $n_jl_Boolean$ = new $c_jl_Boolean$();
  }
  return $n_jl_Boolean$;
}
/** @constructor */
function $c_jl_Byte$() {
  $ct_O__(this);
  $n_jl_Byte$ = this;
}
$c_jl_Byte$.prototype = new $h_O();
$c_jl_Byte$.prototype.constructor = $c_jl_Byte$;
/** @constructor */
function $h_jl_Byte$() {
}
$h_jl_Byte$.prototype = $c_jl_Byte$.prototype;
$c_jl_Byte$.prototype.toString__B__T = (function(b) {
  return ("" + b);
});
var $d_jl_Byte$ = new $TypeData().initClass($c_jl_Byte$, "java.lang.Byte$", ({
  jl_Byte$: 1,
  Ljava_io_Serializable: 1
}));
var $n_jl_Byte$;
function $m_jl_Byte$() {
  if ((!$n_jl_Byte$)) {
    $n_jl_Byte$ = new $c_jl_Byte$();
  }
  return $n_jl_Byte$;
}
/** @constructor */
function $c_jl_Character$() {
  this.jl_Character$__f_nonASCIIZeroDigitCodePoints = null;
  $ct_O__(this);
  $n_jl_Character$ = this;
  this.jl_Character$__f_nonASCIIZeroDigitCodePoints = $constArrUDiffs_I(67, "1C]4m6m=c4]4]4]4]4]4]4]4]4]3g4]2m9]2m1Jm1m9s4g5mm6]3]4mm12>mEm1m6m1]3]=]DI]1<m24mIs4g2c4w9];]4]<]3m3m=m3mH]8]2m=mBHm3]4mK3{gggg2:g=m@]13]4E]");
}
$c_jl_Character$.prototype = new $h_O();
$c_jl_Character$.prototype.constructor = $c_jl_Character$;
/** @constructor */
function $h_jl_Character$() {
}
$h_jl_Character$.prototype = $c_jl_Character$.prototype;
$c_jl_Character$.prototype.hashCode__C__I = (function(value) {
  return value;
});
$c_jl_Character$.prototype.toString__C__T = (function(c) {
  return ("" + $cToS(c));
});
$c_jl_Character$.prototype.digitWithValidRadix__I__I__I = (function(codePoint, radix) {
  if ((codePoint < 256)) {
    var value = (((codePoint >= 48) && (codePoint <= 57)) ? ((codePoint - 48) | 0) : (((codePoint >= 65) && (codePoint <= 90)) ? ((codePoint - 55) | 0) : (((codePoint >= 97) && (codePoint <= 122)) ? ((codePoint - 87) | 0) : (-1))));
  } else if (((codePoint >= 65313) && (codePoint <= 65338))) {
    var value = ((codePoint - 65303) | 0);
  } else if (((codePoint >= 65345) && (codePoint <= 65370))) {
    var value = ((codePoint - 65335) | 0);
  } else {
    var p = $n($m_ju_Arrays$()).binarySearch__AI__I__I(this.jl_Character$__f_nonASCIIZeroDigitCodePoints, codePoint);
    var zeroCodePointIndex = ((p < 0) ? (((-2) - p) | 0) : p);
    if ((zeroCodePointIndex < 0)) {
      var value = (-1);
    } else {
      var v = ((codePoint - $n(this.jl_Character$__f_nonASCIIZeroDigitCodePoints).get(zeroCodePointIndex)) | 0);
      var value = ((v > 9) ? (-1) : v);
    }
  }
  return ((value < radix) ? value : (-1));
});
var $d_jl_Character$ = new $TypeData().initClass($c_jl_Character$, "java.lang.Character$", ({
  jl_Character$: 1,
  Ljava_io_Serializable: 1
}));
var $n_jl_Character$;
function $m_jl_Character$() {
  if ((!$n_jl_Character$)) {
    $n_jl_Character$ = new $c_jl_Character$();
  }
  return $n_jl_Character$;
}
/** @constructor */
function $c_jl_Double$() {
  $ct_O__(this);
  $n_jl_Double$ = this;
}
$c_jl_Double$.prototype = new $h_O();
$c_jl_Double$.prototype.constructor = $c_jl_Double$;
/** @constructor */
function $h_jl_Double$() {
}
$h_jl_Double$.prototype = $c_jl_Double$.prototype;
$c_jl_Double$.prototype.toString__D__T = (function(d) {
  return ("" + d);
});
$c_jl_Double$.prototype.hashCode__D__I = (function(value) {
  return (false ? this.java$lang$Double$$hashCodeForWasm__D__I(value) : this.java$lang$Double$$hashCodeForJS__D__I(value));
});
$c_jl_Double$.prototype.java$lang$Double$$hashCodeForWasm__D__I = (function(value) {
  var $x_1 = this.doubleToRawLongBits__D__J(value);
  var bits_$_lo = $x_1.l;
  var bits_$_hi = $x_1.h;
  var valueInt = $doubleToInt(value);
  var $x_2 = this.doubleToRawLongBits__D__J(valueInt);
  if ($s_RTLong__equals__I__I__I__I__Z($x_2.l, $x_2.h, bits_$_lo, bits_$_hi)) {
    return valueInt;
  } else {
    return (this.java$lang$Double$$isNaNBitPattern__J__Z(bits_$_lo, bits_$_hi) ? $n($m_jl_Long$()).hashCode__J__I(0, 2146959360) : $n($m_jl_Long$()).hashCode__J__I(bits_$_lo, bits_$_hi));
  }
});
$c_jl_Double$.prototype.java$lang$Double$$hashCodeForJS__D__I = (function(value) {
  var valueInt = $uI((value | 0));
  if (((valueInt === value) && ((1.0 / value) !== (-Infinity)))) {
    return valueInt;
  } else if ((value !== value)) {
    return $n($m_jl_Long$()).hashCode__J__I(0, 2146959360);
  } else {
    var $x_2 = $n($m_jl_Long$());
    var $x_1 = this.doubleToRawLongBits__D__J(value);
    return $x_2.hashCode__J__I($x_1.l, $x_1.h);
  }
});
$c_jl_Double$.prototype.doubleToRawLongBits__D__J = (function(value) {
  return $doubleToBits(value);
});
$c_jl_Double$.prototype.java$lang$Double$$isNaNBitPattern__J__Z = (function(bits_$_lo, bits_$_hi) {
  var $x_2 = $s_RTLong__xor__I__I__I__I__J((-1), (-1), 0, (-2147483648));
  var $x_1 = $s_RTLong__and__I__I__I__I__J(bits_$_lo, bits_$_hi, $x_2.l, $x_2.h);
  return $s_RTLong__gt__I__I__I__I__Z($x_1.l, $x_1.h, 0, 2146435072);
});
var $d_jl_Double$ = new $TypeData().initClass($c_jl_Double$, "java.lang.Double$", ({
  jl_Double$: 1,
  Ljava_io_Serializable: 1
}));
var $n_jl_Double$;
function $m_jl_Double$() {
  if ((!$n_jl_Double$)) {
    $n_jl_Double$ = new $c_jl_Double$();
  }
  return $n_jl_Double$;
}
/** @constructor */
function $c_jl_Float$() {
  $ct_O__(this);
  $n_jl_Float$ = this;
}
$c_jl_Float$.prototype = new $h_O();
$c_jl_Float$.prototype.constructor = $c_jl_Float$;
/** @constructor */
function $h_jl_Float$() {
}
$h_jl_Float$.prototype = $c_jl_Float$.prototype;
$c_jl_Float$.prototype.toString__F__T = (function(f) {
  return ("" + f);
});
$c_jl_Float$.prototype.hashCode__F__I = (function(value) {
  return $n($m_jl_Double$()).hashCode__D__I(value);
});
var $d_jl_Float$ = new $TypeData().initClass($c_jl_Float$, "java.lang.Float$", ({
  jl_Float$: 1,
  Ljava_io_Serializable: 1
}));
var $n_jl_Float$;
function $m_jl_Float$() {
  if ((!$n_jl_Float$)) {
    $n_jl_Float$ = new $c_jl_Float$();
  }
  return $n_jl_Float$;
}
/** @constructor */
function $c_jl_IntFloatBits$Bits32$() {
  $ct_jl_IntFloatBits__(this);
  $n_jl_IntFloatBits$Bits32$ = this;
}
$c_jl_IntFloatBits$Bits32$.prototype = new $h_jl_IntFloatBits();
$c_jl_IntFloatBits$Bits32$.prototype.constructor = $c_jl_IntFloatBits$Bits32$;
/** @constructor */
function $h_jl_IntFloatBits$Bits32$() {
}
$h_jl_IntFloatBits$Bits32$.prototype = $c_jl_IntFloatBits$Bits32$.prototype;
$c_jl_IntFloatBits$Bits32$.prototype.zero__I = (function() {
  return 0;
});
$c_jl_IntFloatBits$Bits32$.prototype.minusOne__I = (function() {
  return (-1);
});
$c_jl_IntFloatBits$Bits32$.prototype.maxInt__I = (function() {
  return 2147483647;
});
$c_jl_IntFloatBits$Bits32$.prototype.newIntBox__I__jl_IntFloatBits$Box = (function(x) {
  return new $c_jl_IntFloatBits$Int32Box(x);
});
$c_jl_IntFloatBits$Bits32$.prototype.fromInt32__I__I = (function(x) {
  return x;
});
$c_jl_IntFloatBits$Bits32$.prototype.fromUnsignedInt32__I__I = (function(x) {
  return x;
});
$c_jl_IntFloatBits$Bits32$.prototype.add__I__I__I = (function(x, y) {
  return ((x + y) | 0);
});
$c_jl_IntFloatBits$Bits32$.prototype.sub__I__I__I = (function(x, y) {
  return ((x - y) | 0);
});
$c_jl_IntFloatBits$Bits32$.prototype.mul__I__I__I = (function(x, y) {
  return Math.imul(x, y);
});
$c_jl_IntFloatBits$Bits32$.prototype.xor__I__I__I = (function(x, y) {
  return (x ^ y);
});
$c_jl_IntFloatBits$Bits32$.prototype.ilt__I__I__Z = (function(x, y) {
  return (x < y);
});
$c_jl_IntFloatBits$Bits32$.prototype.unsigned_$greater__I__I__Z = (function(x, y) {
  return $n($m_jl_Integer$()).unsigned_$greater__I__I__Z(x, y);
});
$c_jl_IntFloatBits$Bits32$.prototype.unsigned_$greater__O__O__Z = (function(x, y) {
  return this.unsigned_$greater__I__I__Z($uI(x), $uI(y));
});
$c_jl_IntFloatBits$Bits32$.prototype.ilt__O__O__Z = (function(x, y) {
  return this.ilt__I__I__Z($uI(x), $uI(y));
});
$c_jl_IntFloatBits$Bits32$.prototype.xor__O__O__O = (function(x, y) {
  return this.xor__I__I__I($uI(x), $uI(y));
});
$c_jl_IntFloatBits$Bits32$.prototype.mul__O__O__O = (function(x, y) {
  return this.mul__I__I__I($uI(x), $uI(y));
});
$c_jl_IntFloatBits$Bits32$.prototype.sub__O__O__O = (function(x, y) {
  return this.sub__I__I__I($uI(x), $uI(y));
});
$c_jl_IntFloatBits$Bits32$.prototype.add__O__O__O = (function(x, y) {
  return this.add__I__I__I($uI(x), $uI(y));
});
$c_jl_IntFloatBits$Bits32$.prototype.fromUnsignedInt32__I__O = (function(x) {
  return this.fromUnsignedInt32__I__I(x);
});
$c_jl_IntFloatBits$Bits32$.prototype.fromInt32__I__O = (function(x) {
  return this.fromInt32__I__I(x);
});
$c_jl_IntFloatBits$Bits32$.prototype.newIntBox__O__jl_IntFloatBits$Box = (function(x) {
  return this.newIntBox__I__jl_IntFloatBits$Box($uI(x));
});
$c_jl_IntFloatBits$Bits32$.prototype.maxInt__O = (function() {
  return this.maxInt__I();
});
$c_jl_IntFloatBits$Bits32$.prototype.minusOne__O = (function() {
  return this.minusOne__I();
});
$c_jl_IntFloatBits$Bits32$.prototype.zero__O = (function() {
  return this.zero__I();
});
var $d_jl_IntFloatBits$Bits32$ = new $TypeData().initClass($c_jl_IntFloatBits$Bits32$, "java.lang.IntFloatBits$Bits32$", ({
  jl_IntFloatBits$Bits32$: 1,
  jl_IntFloatBits: 1
}));
var $n_jl_IntFloatBits$Bits32$;
function $m_jl_IntFloatBits$Bits32$() {
  if ((!$n_jl_IntFloatBits$Bits32$)) {
    $n_jl_IntFloatBits$Bits32$ = new $c_jl_IntFloatBits$Bits32$();
  }
  return $n_jl_IntFloatBits$Bits32$;
}
/** @constructor */
function $c_jl_IntFloatBits$Int32Box(value) {
  this.jl_IntFloatBits$Int32Box__f_java$lang$IntFloatBits$Int32Box$$value = 0;
  this.jl_IntFloatBits$Int32Box__f_java$lang$IntFloatBits$Int32Box$$value = value;
  $ct_jl_IntFloatBits$Box__(this);
}
$c_jl_IntFloatBits$Int32Box.prototype = new $h_jl_IntFloatBits$Box();
$c_jl_IntFloatBits$Int32Box.prototype.constructor = $c_jl_IntFloatBits$Int32Box;
/** @constructor */
function $h_jl_IntFloatBits$Int32Box() {
}
$h_jl_IntFloatBits$Int32Box.prototype = $c_jl_IntFloatBits$Int32Box.prototype;
$c_jl_IntFloatBits$Int32Box.prototype.java$lang$IntFloatBits$Int32Box$$value__I = (function() {
  return this.jl_IntFloatBits$Int32Box__f_java$lang$IntFloatBits$Int32Box$$value;
});
$c_jl_IntFloatBits$Int32Box.prototype.java$lang$IntFloatBits$Int32Box$$value_$eq__I__V = (function(x$1) {
  this.jl_IntFloatBits$Int32Box__f_java$lang$IntFloatBits$Int32Box$$value = x$1;
});
$c_jl_IntFloatBits$Int32Box.prototype.apply__I = (function() {
  return this.java$lang$IntFloatBits$Int32Box$$value__I();
});
$c_jl_IntFloatBits$Int32Box.prototype.update__I__V = (function(v) {
  this.java$lang$IntFloatBits$Int32Box$$value_$eq__I__V(v);
});
$c_jl_IntFloatBits$Int32Box.prototype.update__O__V = (function(v) {
  this.update__I__V($uI(v));
});
$c_jl_IntFloatBits$Int32Box.prototype.apply__O = (function() {
  return this.apply__I();
});
var $d_jl_IntFloatBits$Int32Box = new $TypeData().initClass($c_jl_IntFloatBits$Int32Box, "java.lang.IntFloatBits$Int32Box", ({
  jl_IntFloatBits$Int32Box: 1,
  jl_IntFloatBits$Box: 1
}));
/** @constructor */
function $c_jl_Integer$() {
  $ct_O__(this);
  $n_jl_Integer$ = this;
}
$c_jl_Integer$.prototype = new $h_O();
$c_jl_Integer$.prototype.constructor = $c_jl_Integer$;
/** @constructor */
function $h_jl_Integer$() {
}
$h_jl_Integer$.prototype = $c_jl_Integer$.prototype;
$c_jl_Integer$.prototype.parseIntFail__T__E = (function(s) {
  throw new $c_jl_NumberFormatException((("For input string: \"" + s) + "\""));
});
$c_jl_Integer$.prototype.parseInt__T__I = (function(s) {
  return this.java$lang$Integer$$parseIntImpl__T__I__I__I(s, 10, this.divideUnsigned__I__I__I((-2147483648), 10));
});
$c_jl_Integer$.prototype.java$lang$Integer$$parseIntImpl__T__I__I__I = (function(s, radix, overflowBarrier) {
  return $uI($n($m_jl_IntegerLong$()).parseSignedImpl__T__I__O__jl_IntFloatBits__O(s, radix, overflowBarrier, $m_jl_IntFloatBits$Bits32$()));
});
$c_jl_Integer$.prototype.toString__I__T = (function(i) {
  return ("" + i);
});
$c_jl_Integer$.prototype.compare__I__I__I = (function(x, y) {
  return ((x === y) ? 0 : ((x < y) ? (-1) : 1));
});
$c_jl_Integer$.prototype.unsigned_$greater__I__I__Z = (function(x, y) {
  return ((x >>> 0) > (y >>> 0));
});
$c_jl_Integer$.prototype.toUnsignedLong__I__J = (function(x) {
  return $s_RTLong__fromUnsignedInt__I__J(x);
});
$c_jl_Integer$.prototype.toUnsignedDouble__I__D = (function(x) {
  var $x_1 = this.toUnsignedLong__I__J(x);
  return $s_RTLong__toDouble__I__I__D($x_1.l, $x_1.h);
});
$c_jl_Integer$.prototype.divideUnsigned__I__I__I = (function(dividend, divisor) {
  return (((dividend >>> 0) / ($checkIntDivisor(divisor) >>> 0)) | 0);
});
$c_jl_Integer$.prototype.remainderUnsigned__I__I__I = (function(dividend, divisor) {
  return (((dividend >>> 0) % ($checkIntDivisor(divisor) >>> 0)) | 0);
});
$c_jl_Integer$.prototype.rotateLeft__I__I__I = (function(i, distance) {
  return ((i << distance) | ((i >>> ((-distance) | 0)) | 0));
});
$c_jl_Integer$.prototype.numberOfLeadingZeros__I__I = (function(i) {
  return Math.clz32(i);
});
$c_jl_Integer$.prototype.toHexString__I__T = (function(i) {
  return this.java$lang$Integer$$toStringBase__I__I__T(i, 16);
});
$c_jl_Integer$.prototype.java$lang$Integer$$toStringBase__I__I__T = (function(i, base) {
  return $as_T(this.toUnsignedDouble__I__D(i).toString(base));
});
var $d_jl_Integer$ = new $TypeData().initClass($c_jl_Integer$, "java.lang.Integer$", ({
  jl_Integer$: 1,
  Ljava_io_Serializable: 1
}));
var $n_jl_Integer$;
function $m_jl_Integer$() {
  if ((!$n_jl_Integer$)) {
    $n_jl_Integer$ = new $c_jl_Integer$();
  }
  return $n_jl_Integer$;
}
/** @constructor */
function $c_jl_Long$() {
  $ct_O__(this);
  $n_jl_Long$ = this;
}
$c_jl_Long$.prototype = new $h_O();
$c_jl_Long$.prototype.constructor = $c_jl_Long$;
/** @constructor */
function $h_jl_Long$() {
}
$h_jl_Long$.prototype = $c_jl_Long$.prototype;
$c_jl_Long$.prototype.toString__J__T = (function(i_$_lo, i_$_hi) {
  return ("" + $s_RTLong__toString__I__I__T(i_$_lo, i_$_hi));
});
$c_jl_Long$.prototype.hashCode__J__I = (function(value_$_lo, value_$_hi) {
  var $x_1 = $s_RTLong__shr__I__I__I__J(value_$_lo, value_$_hi, 32);
  return (value_$_lo ^ $s_RTLong__toInt__I__I__I($x_1.l, $x_1.h));
});
var $d_jl_Long$ = new $TypeData().initClass($c_jl_Long$, "java.lang.Long$", ({
  jl_Long$: 1,
  Ljava_io_Serializable: 1
}));
var $n_jl_Long$;
function $m_jl_Long$() {
  if ((!$n_jl_Long$)) {
    $n_jl_Long$ = new $c_jl_Long$();
  }
  return $n_jl_Long$;
}
/** @constructor */
function $c_jl_Number() {
}
$c_jl_Number.prototype = new $h_O();
$c_jl_Number.prototype.constructor = $c_jl_Number;
/** @constructor */
function $h_jl_Number() {
}
$h_jl_Number.prototype = $c_jl_Number.prototype;
/** @constructor */
function $c_jl_Short$() {
  $ct_O__(this);
  $n_jl_Short$ = this;
}
$c_jl_Short$.prototype = new $h_O();
$c_jl_Short$.prototype.constructor = $c_jl_Short$;
/** @constructor */
function $h_jl_Short$() {
}
$h_jl_Short$.prototype = $c_jl_Short$.prototype;
$c_jl_Short$.prototype.toString__S__T = (function(s) {
  return ("" + s);
});
var $d_jl_Short$ = new $TypeData().initClass($c_jl_Short$, "java.lang.Short$", ({
  jl_Short$: 1,
  Ljava_io_Serializable: 1
}));
var $n_jl_Short$;
function $m_jl_Short$() {
  if ((!$n_jl_Short$)) {
    $n_jl_Short$ = new $c_jl_Short$();
  }
  return $n_jl_Short$;
}
/** @constructor */
function $c_jl_String$() {
  $ct_O__(this);
  $n_jl_String$ = this;
}
$c_jl_String$.prototype = new $h_O();
$c_jl_String$.prototype.constructor = $c_jl_String$;
/** @constructor */
function $h_jl_String$() {
}
$h_jl_String$.prototype = $c_jl_String$.prototype;
$c_jl_String$.prototype.valueOf__I__T = (function(i) {
  return $f_jl_Integer__toString__T(i);
});
$c_jl_String$.prototype.valueOf__O__T = (function(obj) {
  return ("" + obj);
});
var $d_jl_String$ = new $TypeData().initClass($c_jl_String$, "java.lang.String$", ({
  jl_String$: 1,
  Ljava_io_Serializable: 1
}));
var $n_jl_String$;
function $m_jl_String$() {
  if ((!$n_jl_String$)) {
    $n_jl_String$ = new $c_jl_String$();
  }
  return $n_jl_String$;
}
function $s_jl_Thread__currentThread__jl_Thread() {
  return $n($m_jl_Thread$()).currentThread__jl_Thread();
}
/** @constructor */
function $c_jl_Thread(dummy) {
  this.jl_Thread__f_java$lang$Thread$$interruptedState = false;
  this.jl_Thread__f_name = null;
  $ct_O__(this);
  this.jl_Thread__f_java$lang$Thread$$interruptedState = false;
  this.jl_Thread__f_name = "main";
}
$c_jl_Thread.prototype = new $h_O();
$c_jl_Thread.prototype.constructor = $c_jl_Thread;
/** @constructor */
function $h_jl_Thread() {
}
$h_jl_Thread.prototype = $c_jl_Thread.prototype;
function $as_jl_Thread(obj) {
  return (((obj instanceof $c_jl_Thread) || (obj === null)) ? obj : $throwClassCastException(obj, "java.lang.Thread"));
}
function $isArrayOf_jl_Thread(obj, depth) {
  return (!(!(((obj && obj.$classData) && (obj.$classData.arrayDepth === depth)) && obj.$classData.arrayBase.ancestors.jl_Thread)));
}
function $asArrayOf_jl_Thread(obj, depth) {
  return (($isArrayOf_jl_Thread(obj, depth) || (obj === null)) ? obj : $throwArrayCastException(obj, "Ljava.lang.Thread;", depth));
}
var $d_jl_Thread = new $TypeData().initClass($c_jl_Thread, "java.lang.Thread", ({
  jl_Thread: 1,
  jl_Runnable: 1
}));
function $ct_jl_Throwable__T__jl_Throwable__Z__Z__($thiz, s, e, enableSuppression, writableStackTrace) {
  $thiz.jl_Throwable__f_s = s;
  $thiz.jl_Throwable__f_e = e;
  $thiz.jl_Throwable__f_enableSuppression = enableSuppression;
  $thiz.jl_Throwable__f_writableStackTrace = writableStackTrace;
  $ct_O__($thiz);
  if (writableStackTrace) {
    $thiz.fillInStackTrace__jl_Throwable();
  } else {
    (void 0);
  }
  return $thiz;
}
class $c_jl_Throwable extends Error {
  constructor() {
    super();
    this.jl_Throwable__f_s = null;
    this.jl_Throwable__f_e = null;
    this.jl_Throwable__f_enableSuppression = false;
    this.jl_Throwable__f_writableStackTrace = false;
    this.jl_Throwable__f_jsErrorForStackTrace = null;
  }
  getMessage__T() {
    return this.jl_Throwable__f_s;
  }
  fillInStackTrace__jl_Throwable() {
    this.jl_Throwable__f_jsErrorForStackTrace = $n($m_jl_StackTrace$()).captureJSError__jl_Throwable__O(this);
    return this;
  }
  toString__T() {
    var className = $n(this.getClass__jl_Class()).getName__T();
    var message = this.getMessage__T();
    return ((message === null) ? className : ((("" + className) + ": ") + message));
  }
  js_name__T() {
    return $n(this.getClass__jl_Class()).getName__T();
  }
  js_message__T() {
    var m = this.getMessage__T();
    return ((m === null) ? "" : m);
  }
  $js$exported$meth$toString__O() {
    return this.toString__T();
  }
  $js$exported$prop$name__O() {
    return this.js_name__T();
  }
  $js$exported$prop$message__O() {
    return this.js_message__T();
  }
  getClass__jl_Class() {
    return $c_O.prototype.getClass__jl_Class.call(this);
  }
  hashCode__I() {
    return $c_O.prototype.hashCode__I.call(this);
  }
  get "message"() {
    return this.$js$exported$prop$message__O();
  }
  get "name"() {
    return this.$js$exported$prop$name__O();
  }
  "toString"() {
    return this.$js$exported$meth$toString__O();
  }
}
function $as_jl_Throwable(obj) {
  return (((obj instanceof $c_jl_Throwable) || (obj === null)) ? obj : $throwClassCastException(obj, "java.lang.Throwable"));
}
function $isArrayOf_jl_Throwable(obj, depth) {
  return (!(!(((obj && obj.$classData) && (obj.$classData.arrayDepth === depth)) && obj.$classData.arrayBase.ancestors.jl_Throwable)));
}
function $asArrayOf_jl_Throwable(obj, depth) {
  return (($isArrayOf_jl_Throwable(obj, depth) || (obj === null)) ? obj : $throwArrayCastException(obj, "Ljava.lang.Throwable;", depth));
}
/** @constructor */
function $c_ju_function_Supplier_$$Lambda$eb7e9418ce50bc239f265b12f2f2c8a6c548e73b(f) {
  this.ju_function_Supplier_$$Lambda$eb7e9418ce50bc239f265b12f2f2c8a6c548e73b__f_f = null;
  this.ju_function_Supplier_$$Lambda$eb7e9418ce50bc239f265b12f2f2c8a6c548e73b__f_f = f;
  $ct_O__(this);
}
$c_ju_function_Supplier_$$Lambda$eb7e9418ce50bc239f265b12f2f2c8a6c548e73b.prototype = new $h_O();
$c_ju_function_Supplier_$$Lambda$eb7e9418ce50bc239f265b12f2f2c8a6c548e73b.prototype.constructor = $c_ju_function_Supplier_$$Lambda$eb7e9418ce50bc239f265b12f2f2c8a6c548e73b;
/** @constructor */
function $h_ju_function_Supplier_$$Lambda$eb7e9418ce50bc239f265b12f2f2c8a6c548e73b() {
}
$h_ju_function_Supplier_$$Lambda$eb7e9418ce50bc239f265b12f2f2c8a6c548e73b.prototype = $c_ju_function_Supplier_$$Lambda$eb7e9418ce50bc239f265b12f2f2c8a6c548e73b.prototype;
$c_ju_function_Supplier_$$Lambda$eb7e9418ce50bc239f265b12f2f2c8a6c548e73b.prototype.get__O = (function() {
  return $n(this.ju_function_Supplier_$$Lambda$eb7e9418ce50bc239f265b12f2f2c8a6c548e73b__f_f)();
});
var $d_ju_function_Supplier_$$Lambda$eb7e9418ce50bc239f265b12f2f2c8a6c548e73b = new $TypeData().initClass($c_ju_function_Supplier_$$Lambda$eb7e9418ce50bc239f265b12f2f2c8a6c548e73b, "java.util.function.Supplier.$$Lambda$eb7e9418ce50bc239f265b12f2f2c8a6c548e73b", ({
  ju_function_Supplier_$$Lambda$eb7e9418ce50bc239f265b12f2f2c8a6c548e73b: 1,
  ju_function_Supplier: 1
}));
function $f_s_PartialFunction__$init$__V($thiz) {
}
function $f_s_Product__$init$__V($thiz) {
}
function $f_s_Product__productIterator__sc_Iterator($thiz) {
  return new $c_s_Product$$anon$1($thiz);
}
/** @constructor */
function $c_T2$() {
  $ct_O__(this);
  $n_T2$ = this;
}
$c_T2$.prototype = new $h_O();
$c_T2$.prototype.constructor = $c_T2$;
/** @constructor */
function $h_T2$() {
}
$h_T2$.prototype = $c_T2$.prototype;
$c_T2$.prototype.toString__T = (function() {
  return "Tuple2";
});
$c_T2$.prototype.apply__O__O__T2 = (function(_1, _2) {
  return new $c_T2(_1, _2);
});
var $d_T2$ = new $TypeData().initClass($c_T2$, "scala.Tuple2$", ({
  T2$: 1,
  Ljava_io_Serializable: 1
}));
var $n_T2$;
function $m_T2$() {
  if ((!$n_T2$)) {
    $n_T2$ = new $c_T2$();
  }
  return $n_T2$;
}
function $f_sc_IterableFactory__$init$__V($thiz) {
}
function $f_scg_DefaultSerializable__$init$__V($thiz) {
}
/** @constructor */
function $c_sci_LazyList$Uninitialized$() {
  $ct_O__(this);
  $n_sci_LazyList$Uninitialized$ = this;
}
$c_sci_LazyList$Uninitialized$.prototype = new $h_O();
$c_sci_LazyList$Uninitialized$.prototype.constructor = $c_sci_LazyList$Uninitialized$;
/** @constructor */
function $h_sci_LazyList$Uninitialized$() {
}
$h_sci_LazyList$Uninitialized$.prototype = $c_sci_LazyList$Uninitialized$.prototype;
var $d_sci_LazyList$Uninitialized$ = new $TypeData().initClass($c_sci_LazyList$Uninitialized$, "scala.collection.immutable.LazyList$Uninitialized$", ({
  sci_LazyList$Uninitialized$: 1,
  Ljava_io_Serializable: 1
}));
var $n_sci_LazyList$Uninitialized$;
function $m_sci_LazyList$Uninitialized$() {
  if ((!$n_sci_LazyList$Uninitialized$)) {
    $n_sci_LazyList$Uninitialized$ = new $c_sci_LazyList$Uninitialized$();
  }
  return $n_sci_LazyList$Uninitialized$;
}
/** @constructor */
function $c_sci_List$$anon$1() {
  $ct_O__(this);
}
$c_sci_List$$anon$1.prototype = new $h_O();
$c_sci_List$$anon$1.prototype.constructor = $c_sci_List$$anon$1;
/** @constructor */
function $h_sci_List$$anon$1() {
}
$h_sci_List$$anon$1.prototype = $c_sci_List$$anon$1.prototype;
$c_sci_List$$anon$1.prototype.toString__T = (function() {
  return $f_F1__toString__T(this);
});
$c_sci_List$$anon$1.prototype.apply__O__O = (function(x) {
  return this;
});
var $d_sci_List$$anon$1 = new $TypeData().initClass($c_sci_List$$anon$1, "scala.collection.immutable.List$$anon$1", ({
  sci_List$$anon$1: 1,
  F1: 1
}));
function $p_sci_Range$__description__I__I__I__Z__T($thiz, start, end, step, isInclusive) {
  return ((((("" + start) + (isInclusive ? " to " : " until ")) + end) + " by ") + step);
}
/** @constructor */
function $c_sci_Range$() {
  $ct_O__(this);
  $n_sci_Range$ = this;
}
$c_sci_Range$.prototype = new $h_O();
$c_sci_Range$.prototype.constructor = $c_sci_Range$;
/** @constructor */
function $h_sci_Range$() {
}
$h_sci_Range$.prototype = $c_sci_Range$.prototype;
$c_sci_Range$.prototype.scala$collection$immutable$Range$$fail__I__I__I__Z__E = (function(start, end, step, isInclusive) {
  throw $ct_jl_IllegalArgumentException__T__(new $c_jl_IllegalArgumentException(), ($p_sci_Range$__description__I__I__I__Z__T(this, start, end, step, isInclusive) + ": seqs cannot contain more than Int.MaxValue elements."));
});
$c_sci_Range$.prototype.apply__I__I__sci_Range$Exclusive = (function(start, end) {
  return new $c_sci_Range$Exclusive(start, end, 1);
});
var $d_sci_Range$ = new $TypeData().initClass($c_sci_Range$, "scala.collection.immutable.Range$", ({
  sci_Range$: 1,
  Ljava_io_Serializable: 1
}));
var $n_sci_Range$;
function $m_sci_Range$() {
  if ((!$n_sci_Range$)) {
    $n_sci_Range$ = new $c_sci_Range$();
  }
  return $n_sci_Range$;
}
function $f_scm_Cloneable__$init$__V($thiz) {
}
function $f_scm_Growable__$init$__V($thiz) {
}
/** @constructor */
function $c_s_math_Equiv$() {
  $ct_O__(this);
  $n_s_math_Equiv$ = this;
  $f_s_math_LowPriorityEquiv__$init$__V(this);
  var optionSeed = 43;
}
$c_s_math_Equiv$.prototype = new $h_O();
$c_s_math_Equiv$.prototype.constructor = $c_s_math_Equiv$;
/** @constructor */
function $h_s_math_Equiv$() {
}
$h_s_math_Equiv$.prototype = $c_s_math_Equiv$.prototype;
var $d_s_math_Equiv$ = new $TypeData().initClass($c_s_math_Equiv$, "scala.math.Equiv$", ({
  s_math_Equiv$: 1,
  s_math_LowPriorityEquiv: 1
}));
var $n_s_math_Equiv$;
function $m_s_math_Equiv$() {
  if ((!$n_s_math_Equiv$)) {
    $n_s_math_Equiv$ = new $c_s_math_Equiv$();
  }
  return $n_s_math_Equiv$;
}
/** @constructor */
function $c_s_math_Ordering$() {
  $ct_O__(this);
  $n_s_math_Ordering$ = this;
  $f_s_math_LowPriorityOrderingImplicits__$init$__V(this);
  var reverseSeed = 41;
  var optionSeed = 43;
}
$c_s_math_Ordering$.prototype = new $h_O();
$c_s_math_Ordering$.prototype.constructor = $c_s_math_Ordering$;
/** @constructor */
function $h_s_math_Ordering$() {
}
$h_s_math_Ordering$.prototype = $c_s_math_Ordering$.prototype;
var $d_s_math_Ordering$ = new $TypeData().initClass($c_s_math_Ordering$, "scala.math.Ordering$", ({
  s_math_Ordering$: 1,
  s_math_LowPriorityOrderingImplicits: 1
}));
var $n_s_math_Ordering$;
function $m_s_math_Ordering$() {
  if ((!$n_s_math_Ordering$)) {
    $n_s_math_Ordering$ = new $c_s_math_Ordering$();
  }
  return $n_s_math_Ordering$;
}
/** @constructor */
function $c_s_package$$anon$1() {
  $ct_O__(this);
}
$c_s_package$$anon$1.prototype = new $h_O();
$c_s_package$$anon$1.prototype.constructor = $c_s_package$$anon$1;
/** @constructor */
function $h_s_package$$anon$1() {
}
$h_s_package$$anon$1.prototype = $c_s_package$$anon$1.prototype;
$c_s_package$$anon$1.prototype.toString__T = (function() {
  return "object AnyRef";
});
var $d_s_package$$anon$1 = new $TypeData().initClass($c_s_package$$anon$1, "scala.package$$anon$1", ({
  s_package$$anon$1: 1,
  s_Specializable: 1
}));
function $ct_sr_AbstractFunction0__($thiz) {
  $ct_O__($thiz);
  $f_F0__$init$__V($thiz);
  return $thiz;
}
/** @constructor */
function $c_sr_AbstractFunction0() {
}
$c_sr_AbstractFunction0.prototype = new $h_O();
$c_sr_AbstractFunction0.prototype.constructor = $c_sr_AbstractFunction0;
/** @constructor */
function $h_sr_AbstractFunction0() {
}
$h_sr_AbstractFunction0.prototype = $c_sr_AbstractFunction0.prototype;
$c_sr_AbstractFunction0.prototype.toString__T = (function() {
  return $f_F0__toString__T(this);
});
function $ct_sr_AbstractFunction1__($thiz) {
  $ct_O__($thiz);
  $f_F1__$init$__V($thiz);
  return $thiz;
}
/** @constructor */
function $c_sr_AbstractFunction1() {
}
$c_sr_AbstractFunction1.prototype = new $h_O();
$c_sr_AbstractFunction1.prototype.constructor = $c_sr_AbstractFunction1;
/** @constructor */
function $h_sr_AbstractFunction1() {
}
$h_sr_AbstractFunction1.prototype = $c_sr_AbstractFunction1.prototype;
$c_sr_AbstractFunction1.prototype.toString__T = (function() {
  return $f_F1__toString__T(this);
});
function $s_sr_IntRef__create__I__sr_IntRef(elem) {
  return $n($m_sr_IntRef$()).create__I__sr_IntRef(elem);
}
/** @constructor */
function $c_sr_IntRef(elem) {
  this.sr_IntRef__f_elem = 0;
  this.sr_IntRef__f_elem = elem;
  $ct_O__(this);
}
$c_sr_IntRef.prototype = new $h_O();
$c_sr_IntRef.prototype.constructor = $c_sr_IntRef;
/** @constructor */
function $h_sr_IntRef() {
}
$h_sr_IntRef.prototype = $c_sr_IntRef.prototype;
$c_sr_IntRef.prototype.elem__I = (function() {
  return this.sr_IntRef__f_elem;
});
$c_sr_IntRef.prototype.toString__T = (function() {
  return $s_T__valueOf__I__T(this.elem__I());
});
var $d_sr_IntRef = new $TypeData().initClass($c_sr_IntRef, "scala.runtime.IntRef", ({
  sr_IntRef: 1,
  Ljava_io_Serializable: 1
}));
/** @constructor */
function $c_sr_IntRef$() {
  $ct_O__(this);
  $n_sr_IntRef$ = this;
}
$c_sr_IntRef$.prototype = new $h_O();
$c_sr_IntRef$.prototype.constructor = $c_sr_IntRef$;
/** @constructor */
function $h_sr_IntRef$() {
}
$h_sr_IntRef$.prototype = $c_sr_IntRef$.prototype;
$c_sr_IntRef$.prototype.create__I__sr_IntRef = (function(elem) {
  return new $c_sr_IntRef(elem);
});
var $d_sr_IntRef$ = new $TypeData().initClass($c_sr_IntRef$, "scala.runtime.IntRef$", ({
  sr_IntRef$: 1,
  Ljava_io_Serializable: 1
}));
var $n_sr_IntRef$;
function $m_sr_IntRef$() {
  if ((!$n_sr_IntRef$)) {
    $n_sr_IntRef$ = new $c_sr_IntRef$();
  }
  return $n_sr_IntRef$;
}
function $s_sr_ObjectRef__create__O__sr_ObjectRef(elem) {
  return $n($m_sr_ObjectRef$()).create__O__sr_ObjectRef(elem);
}
/** @constructor */
function $c_sr_ObjectRef(elem) {
  this.sr_ObjectRef__f_elem = null;
  this.sr_ObjectRef__f_elem = elem;
  $ct_O__(this);
}
$c_sr_ObjectRef.prototype = new $h_O();
$c_sr_ObjectRef.prototype.constructor = $c_sr_ObjectRef;
/** @constructor */
function $h_sr_ObjectRef() {
}
$h_sr_ObjectRef.prototype = $c_sr_ObjectRef.prototype;
$c_sr_ObjectRef.prototype.elem__O = (function() {
  return this.sr_ObjectRef__f_elem;
});
$c_sr_ObjectRef.prototype.toString__T = (function() {
  return $s_T__valueOf__O__T(this.elem__O());
});
var $d_sr_ObjectRef = new $TypeData().initClass($c_sr_ObjectRef, "scala.runtime.ObjectRef", ({
  sr_ObjectRef: 1,
  Ljava_io_Serializable: 1
}));
/** @constructor */
function $c_sr_ObjectRef$() {
  $ct_O__(this);
  $n_sr_ObjectRef$ = this;
}
$c_sr_ObjectRef$.prototype = new $h_O();
$c_sr_ObjectRef$.prototype.constructor = $c_sr_ObjectRef$;
/** @constructor */
function $h_sr_ObjectRef$() {
}
$h_sr_ObjectRef$.prototype = $c_sr_ObjectRef$.prototype;
$c_sr_ObjectRef$.prototype.create__O__sr_ObjectRef = (function(elem) {
  return new $c_sr_ObjectRef(elem);
});
var $d_sr_ObjectRef$ = new $TypeData().initClass($c_sr_ObjectRef$, "scala.runtime.ObjectRef$", ({
  sr_ObjectRef$: 1,
  Ljava_io_Serializable: 1
}));
var $n_sr_ObjectRef$;
function $m_sr_ObjectRef$() {
  if ((!$n_sr_ObjectRef$)) {
    $n_sr_ObjectRef$ = new $c_sr_ObjectRef$();
  }
  return $n_sr_ObjectRef$;
}
/** @constructor */
function $c_s_util_hashing_MurmurHash3$() {
  this.s_util_hashing_MurmurHash3$__f_seqSeed = 0;
  this.s_util_hashing_MurmurHash3$__f_mapSeed = 0;
  this.s_util_hashing_MurmurHash3$__f_setSeed = 0;
  this.s_util_hashing_MurmurHash3$__f_emptyMapHash = 0;
  $ct_s_util_hashing_MurmurHash3__(this);
  $n_s_util_hashing_MurmurHash3$ = this;
  this.s_util_hashing_MurmurHash3$__f_seqSeed = $f_T__hashCode__I("Seq");
  this.s_util_hashing_MurmurHash3$__f_mapSeed = $f_T__hashCode__I("Map");
  this.s_util_hashing_MurmurHash3$__f_setSeed = $f_T__hashCode__I("Set");
  this.s_util_hashing_MurmurHash3$__f_emptyMapHash = this.unorderedHash__sc_IterableOnce__I__I($n($m_s_package$()).Nil__sci_Nil$(), this.mapSeed__I());
}
$c_s_util_hashing_MurmurHash3$.prototype = new $h_s_util_hashing_MurmurHash3();
$c_s_util_hashing_MurmurHash3$.prototype.constructor = $c_s_util_hashing_MurmurHash3$;
/** @constructor */
function $h_s_util_hashing_MurmurHash3$() {
}
$h_s_util_hashing_MurmurHash3$.prototype = $c_s_util_hashing_MurmurHash3$.prototype;
$c_s_util_hashing_MurmurHash3$.prototype.seqSeed__I = (function() {
  return this.s_util_hashing_MurmurHash3$__f_seqSeed;
});
$c_s_util_hashing_MurmurHash3$.prototype.mapSeed__I = (function() {
  return this.s_util_hashing_MurmurHash3$__f_mapSeed;
});
$c_s_util_hashing_MurmurHash3$.prototype.rangeHash__I__I__I__I = (function(start, step, last) {
  return this.rangeHash__I__I__I__I__I(start, step, last, this.seqSeed__I());
});
$c_s_util_hashing_MurmurHash3$.prototype.seqHash__sc_Seq__I = (function(xs) {
  var x1 = xs;
  if ($is_sc_IndexedSeq(x1)) {
    var x2 = $as_sc_IndexedSeq(x1);
    return this.indexedSeqHash__sc_IndexedSeq__I__I(x2, this.seqSeed__I());
  } else if ((x1 instanceof $c_sci_List)) {
    var x3 = $as_sci_List(x1);
    return this.listHash__sci_List__I__I(x3, this.seqSeed__I());
  } else {
    return this.orderedHash__sc_IterableOnce__I__I(x1, this.seqSeed__I());
  }
});
var $d_s_util_hashing_MurmurHash3$ = new $TypeData().initClass($c_s_util_hashing_MurmurHash3$, "scala.util.hashing.MurmurHash3$", ({
  s_util_hashing_MurmurHash3$: 1,
  s_util_hashing_MurmurHash3: 1
}));
var $n_s_util_hashing_MurmurHash3$;
function $m_s_util_hashing_MurmurHash3$() {
  if ((!$n_s_util_hashing_MurmurHash3$)) {
    $n_s_util_hashing_MurmurHash3$ = new $c_s_util_hashing_MurmurHash3$();
  }
  return $n_s_util_hashing_MurmurHash3$;
}
/** @constructor */
function $c_jl_Class($data) {
  this.data = $data;
  $ct_O__(this);
}
$c_jl_Class.prototype = new $h_O();
$c_jl_Class.prototype.constructor = $c_jl_Class;
/** @constructor */
function $h_jl_Class() {
}
$h_jl_Class.prototype = $c_jl_Class.prototype;
$c_jl_Class.prototype.toString__T = (function() {
  return (("" + (this.isInterface__Z() ? "interface " : (this.isPrimitive__Z() ? "" : "class "))) + this.getName__T());
});
$c_jl_Class.prototype.isInterface__Z = (function() {
  return this.data.isInterface;
});
$c_jl_Class.prototype.isPrimitive__Z = (function() {
  return this.data.isPrimitive;
});
$c_jl_Class.prototype.getName__T = (function() {
  return this.data.name;
});
var $d_jl_Class = new $TypeData().initClass($c_jl_Class, "java.lang.Class", ({
  jl_Class: 1,
  Ljava_io_Serializable: 1,
  jl_constant_Constable: 1
}));
function $ct_jl_Error__T__jl_Throwable__Z__Z__($thiz, s, e, enableSuppression, writableStackTrace) {
  $ct_jl_Throwable__T__jl_Throwable__Z__Z__($thiz, s, e, enableSuppression, writableStackTrace);
  return $thiz;
}
function $ct_jl_Error__T__jl_Throwable__($thiz, message, cause) {
  $ct_jl_Error__T__jl_Throwable__Z__Z__($thiz, message, cause, true, true);
  return $thiz;
}
class $c_jl_Error extends $c_jl_Throwable {
}
function $ct_jl_Exception__T__jl_Throwable__Z__Z__($thiz, s, e, enableSuppression, writableStackTrace) {
  $ct_jl_Throwable__T__jl_Throwable__Z__Z__($thiz, s, e, enableSuppression, writableStackTrace);
  return $thiz;
}
function $ct_jl_Exception__T__jl_Throwable__($thiz, message, cause) {
  $ct_jl_Exception__T__jl_Throwable__Z__Z__($thiz, message, cause, true, true);
  return $thiz;
}
function $ct_jl_Exception__T__($thiz, s) {
  $ct_jl_Exception__T__jl_Throwable__($thiz, s, null);
  return $thiz;
}
class $c_jl_Exception extends $c_jl_Throwable {
}
function $as_jl_Exception(obj) {
  return (((obj instanceof $c_jl_Exception) || (obj === null)) ? obj : $throwClassCastException(obj, "java.lang.Exception"));
}
function $isArrayOf_jl_Exception(obj, depth) {
  return (!(!(((obj && obj.$classData) && (obj.$classData.arrayDepth === depth)) && obj.$classData.arrayBase.ancestors.jl_Exception)));
}
function $asArrayOf_jl_Exception(obj, depth) {
  return (($isArrayOf_jl_Exception(obj, depth) || (obj === null)) ? obj : $throwArrayCastException(obj, "Ljava.lang.Exception;", depth));
}
var $d_jl_Exception = new $TypeData().initClass($c_jl_Exception, "java.lang.Exception", ({
  jl_Exception: 1,
  jl_Throwable: 1,
  Ljava_io_Serializable: 1
}));
/** @constructor */
function $c_s_Double$() {
  $ct_O__(this);
  $n_s_Double$ = this;
}
$c_s_Double$.prototype = new $h_O();
$c_s_Double$.prototype.constructor = $c_s_Double$;
/** @constructor */
function $h_s_Double$() {
}
$h_s_Double$.prototype = $c_s_Double$.prototype;
$c_s_Double$.prototype.toString__T = (function() {
  return "object scala.Double";
});
$c_s_Double$.prototype.max__D__D__D = (function(self, that) {
  return $s_jl_Math__max__D__D__D(self, that);
});
$c_s_Double$.prototype.min__D__D__D = (function(self, that) {
  return $s_jl_Math__min__D__D__D(self, that);
});
var $d_s_Double$ = new $TypeData().initClass($c_s_Double$, "scala.Double$", ({
  s_Double$: 1,
  s_Specializable: 1,
  s_AnyValCompanion: 1
}));
var $n_s_Double$;
function $m_s_Double$() {
  if ((!$n_s_Double$)) {
    $n_s_Double$ = new $c_s_Double$();
  }
  return $n_s_Double$;
}
/** @constructor */
function $c_s_Int$() {
  $ct_O__(this);
  $n_s_Int$ = this;
}
$c_s_Int$.prototype = new $h_O();
$c_s_Int$.prototype.constructor = $c_s_Int$;
/** @constructor */
function $h_s_Int$() {
}
$h_s_Int$.prototype = $c_s_Int$.prototype;
$c_s_Int$.prototype.toString__T = (function() {
  return "object scala.Int";
});
$c_s_Int$.prototype.until__I__I__sci_Range = (function(self, end) {
  return $n($n($m_s_package$()).Range__sci_Range$()).apply__I__I__sci_Range$Exclusive(self, end);
});
var $d_s_Int$ = new $TypeData().initClass($c_s_Int$, "scala.Int$", ({
  s_Int$: 1,
  s_Specializable: 1,
  s_AnyValCompanion: 1
}));
var $n_s_Int$;
function $m_s_Int$() {
  if ((!$n_s_Int$)) {
    $n_s_Int$ = new $c_s_Int$();
  }
  return $n_s_Int$;
}
function $f_s_Product2__productArity__I($thiz) {
  return 2;
}
function $f_s_Product2__productElement__I__O($thiz, n) {
  var x1 = n;
  switch (x1) {
    case 0: {
      return $thiz._1__O();
      break;
    }
    case 1: {
      return $thiz._2__O();
      break;
    }
    default: {
      throw $ct_jl_IndexOutOfBoundsException__T__(new $c_jl_IndexOutOfBoundsException(), (("" + n) + " is out of bounds (min 0, max 1)"));
    }
  }
}
function $f_s_Product2__$init$__V($thiz) {
}
function $ct_sc_IterableFactory$Delegate__sc_IterableFactory__($thiz, delegate) {
  $thiz.sc_IterableFactory$Delegate__f_delegate = delegate;
  $ct_O__($thiz);
  $f_sc_IterableFactory__$init$__V($thiz);
  return $thiz;
}
/** @constructor */
function $c_sc_IterableFactory$Delegate() {
  this.sc_IterableFactory$Delegate__f_delegate = null;
}
$c_sc_IterableFactory$Delegate.prototype = new $h_O();
$c_sc_IterableFactory$Delegate.prototype.constructor = $c_sc_IterableFactory$Delegate;
/** @constructor */
function $h_sc_IterableFactory$Delegate() {
}
$h_sc_IterableFactory$Delegate.prototype = $c_sc_IterableFactory$Delegate.prototype;
function $f_sc_IterableOps__$init$__V($thiz) {
}
function $f_sc_Iterator__$init$__V($thiz) {
}
function $f_sc_Iterator__iterator__sc_Iterator($thiz) {
  return $thiz;
}
function $f_sc_Iterator__isEmpty__Z($thiz) {
  return (!$thiz.hasNext__Z());
}
function $f_sc_Iterator__toString__T($thiz) {
  return "<iterator>";
}
/** @constructor */
function $c_sc_Iterator$() {
  this.sc_Iterator$__f__empty = null;
  $ct_O__(this);
  $n_sc_Iterator$ = this;
  $f_sc_IterableFactory__$init$__V(this);
  this.sc_Iterator$__f__empty = new $c_sc_Iterator$$anon$19();
}
$c_sc_Iterator$.prototype = new $h_O();
$c_sc_Iterator$.prototype.constructor = $c_sc_Iterator$;
/** @constructor */
function $h_sc_Iterator$() {
}
$h_sc_Iterator$.prototype = $c_sc_Iterator$.prototype;
$c_sc_Iterator$.prototype.empty__sc_Iterator = (function() {
  return this.sc_Iterator$__f__empty;
});
$c_sc_Iterator$.prototype.single__O__sc_Iterator = (function(a) {
  return new $c_sc_Iterator$$anon$20(a);
});
var $d_sc_Iterator$ = new $TypeData().initClass($c_sc_Iterator$, "scala.collection.Iterator$", ({
  sc_Iterator$: 1,
  Ljava_io_Serializable: 1,
  sc_IterableFactory: 1
}));
var $n_sc_Iterator$;
function $m_sc_Iterator$() {
  if ((!$n_sc_Iterator$)) {
    $n_sc_Iterator$ = new $c_sc_Iterator$();
  }
  return $n_sc_Iterator$;
}
function $f_sc_SeqFactory__$init$__V($thiz) {
}
function $f_scm_Builder__$init$__V($thiz) {
}
/** @constructor */
function $c_sr_AbstractFunction0_$$Lambda$07eded5776954a9c145e92c329afd52873ad179c(f) {
  this.sr_AbstractFunction0_$$Lambda$07eded5776954a9c145e92c329afd52873ad179c__f_f = null;
  this.sr_AbstractFunction0_$$Lambda$07eded5776954a9c145e92c329afd52873ad179c__f_f = f;
  $ct_sr_AbstractFunction0__(this);
}
$c_sr_AbstractFunction0_$$Lambda$07eded5776954a9c145e92c329afd52873ad179c.prototype = new $h_sr_AbstractFunction0();
$c_sr_AbstractFunction0_$$Lambda$07eded5776954a9c145e92c329afd52873ad179c.prototype.constructor = $c_sr_AbstractFunction0_$$Lambda$07eded5776954a9c145e92c329afd52873ad179c;
/** @constructor */
function $h_sr_AbstractFunction0_$$Lambda$07eded5776954a9c145e92c329afd52873ad179c() {
}
$h_sr_AbstractFunction0_$$Lambda$07eded5776954a9c145e92c329afd52873ad179c.prototype = $c_sr_AbstractFunction0_$$Lambda$07eded5776954a9c145e92c329afd52873ad179c.prototype;
$c_sr_AbstractFunction0_$$Lambda$07eded5776954a9c145e92c329afd52873ad179c.prototype.apply__O = (function() {
  return $n(this.sr_AbstractFunction0_$$Lambda$07eded5776954a9c145e92c329afd52873ad179c__f_f)();
});
var $d_sr_AbstractFunction0_$$Lambda$07eded5776954a9c145e92c329afd52873ad179c = new $TypeData().initClass($c_sr_AbstractFunction0_$$Lambda$07eded5776954a9c145e92c329afd52873ad179c, "scala.runtime.AbstractFunction0.$$Lambda$07eded5776954a9c145e92c329afd52873ad179c", ({
  sr_AbstractFunction0_$$Lambda$07eded5776954a9c145e92c329afd52873ad179c: 1,
  sr_AbstractFunction0: 1,
  F0: 1
}));
/** @constructor */
function $c_sr_AbstractFunction1_$$Lambda$7afc3dd0acc1681fb022ef921c83979087aaa919(f) {
  this.sr_AbstractFunction1_$$Lambda$7afc3dd0acc1681fb022ef921c83979087aaa919__f_f = null;
  this.sr_AbstractFunction1_$$Lambda$7afc3dd0acc1681fb022ef921c83979087aaa919__f_f = f;
  $ct_sr_AbstractFunction1__(this);
}
$c_sr_AbstractFunction1_$$Lambda$7afc3dd0acc1681fb022ef921c83979087aaa919.prototype = new $h_sr_AbstractFunction1();
$c_sr_AbstractFunction1_$$Lambda$7afc3dd0acc1681fb022ef921c83979087aaa919.prototype.constructor = $c_sr_AbstractFunction1_$$Lambda$7afc3dd0acc1681fb022ef921c83979087aaa919;
/** @constructor */
function $h_sr_AbstractFunction1_$$Lambda$7afc3dd0acc1681fb022ef921c83979087aaa919() {
}
$h_sr_AbstractFunction1_$$Lambda$7afc3dd0acc1681fb022ef921c83979087aaa919.prototype = $c_sr_AbstractFunction1_$$Lambda$7afc3dd0acc1681fb022ef921c83979087aaa919.prototype;
$c_sr_AbstractFunction1_$$Lambda$7afc3dd0acc1681fb022ef921c83979087aaa919.prototype.apply__O__O = (function(x0) {
  return $n(this.sr_AbstractFunction1_$$Lambda$7afc3dd0acc1681fb022ef921c83979087aaa919__f_f)(x0);
});
var $d_sr_AbstractFunction1_$$Lambda$7afc3dd0acc1681fb022ef921c83979087aaa919 = new $TypeData().initClass($c_sr_AbstractFunction1_$$Lambda$7afc3dd0acc1681fb022ef921c83979087aaa919, "scala.runtime.AbstractFunction1.$$Lambda$7afc3dd0acc1681fb022ef921c83979087aaa919", ({
  sr_AbstractFunction1_$$Lambda$7afc3dd0acc1681fb022ef921c83979087aaa919: 1,
  sr_AbstractFunction1: 1,
  F1: 1
}));
function $f_jl_Boolean__booleanValue__Z($thiz) {
  return $uZ($thiz);
}
function $f_jl_Boolean__hashCode__I($thiz) {
  return ($f_jl_Boolean__booleanValue__Z($thiz) ? 1231 : 1237);
}
function $f_jl_Boolean__toString__T($thiz) {
  return $n($m_jl_Boolean$()).toString__Z__T($f_jl_Boolean__booleanValue__Z($thiz));
}
var $d_jl_Boolean = new $TypeData().initClass(0, "java.lang.Boolean", ({
  jl_Boolean: 1,
  Ljava_io_Serializable: 1,
  jl_Comparable: 1,
  jl_constant_Constable: 1
}), ((x) => ((typeof x) === "boolean")));
function $f_jl_Character__charValue__C($thiz) {
  return $uC($bC($thiz));
}
function $f_jl_Character__hashCode__I($thiz) {
  return $n($m_jl_Character$()).hashCode__C__I($f_jl_Character__charValue__C($thiz));
}
function $f_jl_Character__toString__T($thiz) {
  return $n($m_jl_Character$()).toString__C__T($f_jl_Character__charValue__C($thiz));
}
var $d_jl_Character = new $TypeData().initClass(0, "java.lang.Character", ({
  jl_Character: 1,
  Ljava_io_Serializable: 1,
  jl_Comparable: 1,
  jl_constant_Constable: 1
}), ((x) => (x instanceof $Char)));
function $ct_jl_RuntimeException__T__jl_Throwable__Z__Z__($thiz, s, e, enableSuppression, writableStackTrace) {
  $ct_jl_Exception__T__jl_Throwable__Z__Z__($thiz, s, e, enableSuppression, writableStackTrace);
  return $thiz;
}
function $ct_jl_RuntimeException__T__jl_Throwable__($thiz, message, cause) {
  $ct_jl_RuntimeException__T__jl_Throwable__Z__Z__($thiz, message, cause, true, true);
  return $thiz;
}
function $ct_jl_RuntimeException__T__($thiz, s) {
  $ct_jl_RuntimeException__T__jl_Throwable__($thiz, s, null);
  return $thiz;
}
function $ct_jl_RuntimeException__($thiz) {
  $ct_jl_RuntimeException__T__jl_Throwable__($thiz, null, null);
  return $thiz;
}
class $c_jl_RuntimeException extends $c_jl_Exception {
}
var $d_jl_RuntimeException = new $TypeData().initClass($c_jl_RuntimeException, "java.lang.RuntimeException", ({
  jl_RuntimeException: 1,
  jl_Exception: 1,
  jl_Throwable: 1,
  Ljava_io_Serializable: 1
}));
function $ct_jl_StringBuilder__($thiz) {
  $ct_O__($thiz);
  $f_jl_CharSequence__$init$__V($thiz);
  $thiz.jl_StringBuilder__f_java$lang$StringBuilder$$content = "";
  return $thiz;
}
function $ct_jl_StringBuilder__T__($thiz, str) {
  $ct_jl_StringBuilder__($thiz);
  $thiz.jl_StringBuilder__f_java$lang$StringBuilder$$content = $as_T($n($m_ju_Objects$()).requireNonNull__O__O(str));
  return $thiz;
}
/** @constructor */
function $c_jl_StringBuilder() {
  this.jl_StringBuilder__f_java$lang$StringBuilder$$content = null;
}
$c_jl_StringBuilder.prototype = new $h_O();
$c_jl_StringBuilder.prototype.constructor = $c_jl_StringBuilder;
/** @constructor */
function $h_jl_StringBuilder() {
}
$h_jl_StringBuilder.prototype = $c_jl_StringBuilder.prototype;
$c_jl_StringBuilder.prototype.append__O__jl_StringBuilder = (function(obj) {
  this.jl_StringBuilder__f_java$lang$StringBuilder$$content = (("" + this.jl_StringBuilder__f_java$lang$StringBuilder$$content) + obj);
  return this;
});
$c_jl_StringBuilder.prototype.append__T__jl_StringBuilder = (function(str) {
  this.jl_StringBuilder__f_java$lang$StringBuilder$$content = (("" + this.jl_StringBuilder__f_java$lang$StringBuilder$$content) + str);
  return this;
});
$c_jl_StringBuilder.prototype.toString__T = (function() {
  return this.jl_StringBuilder__f_java$lang$StringBuilder$$content;
});
$c_jl_StringBuilder.prototype.length__I = (function() {
  return $f_T__length__I($n(this.jl_StringBuilder__f_java$lang$StringBuilder$$content));
});
$c_jl_StringBuilder.prototype.charAt__I__C = (function(index) {
  return $f_T__charAt__I__C($n(this.jl_StringBuilder__f_java$lang$StringBuilder$$content), index);
});
var $d_jl_StringBuilder = new $TypeData().initClass($c_jl_StringBuilder, "java.lang.StringBuilder", ({
  jl_StringBuilder: 1,
  jl_CharSequence: 1,
  jl_Appendable: 1,
  Ljava_io_Serializable: 1
}));
function $ct_jl_VirtualMachineError__T__jl_Throwable__($thiz, message, cause) {
  $ct_jl_Error__T__jl_Throwable__($thiz, message, cause);
  return $thiz;
}
class $c_jl_VirtualMachineError extends $c_jl_Error {
}
/** @constructor */
function $c_ju_internal_GenericArrayOps$IntArrayOps$() {
  $ct_O__(this);
  $n_ju_internal_GenericArrayOps$IntArrayOps$ = this;
  $f_ju_Comparator__$init$__V(this);
}
$c_ju_internal_GenericArrayOps$IntArrayOps$.prototype = new $h_O();
$c_ju_internal_GenericArrayOps$IntArrayOps$.prototype.constructor = $c_ju_internal_GenericArrayOps$IntArrayOps$;
/** @constructor */
function $h_ju_internal_GenericArrayOps$IntArrayOps$() {
}
$h_ju_internal_GenericArrayOps$IntArrayOps$.prototype = $c_ju_internal_GenericArrayOps$IntArrayOps$.prototype;
$c_ju_internal_GenericArrayOps$IntArrayOps$.prototype.get__AI__I__I = (function(a, i) {
  return $n(a).get(i);
});
$c_ju_internal_GenericArrayOps$IntArrayOps$.prototype.compare__I__I__I = (function(x, y) {
  return $n($m_jl_Integer$()).compare__I__I__I(x, y);
});
$c_ju_internal_GenericArrayOps$IntArrayOps$.prototype.compare__O__O__I = (function(o1, o2) {
  return this.compare__I__I__I($uI(o1), $uI(o2));
});
$c_ju_internal_GenericArrayOps$IntArrayOps$.prototype.get__O__I__O = (function(a, i) {
  return this.get__AI__I__I($asArrayOf_I(a, 1), i);
});
var $d_ju_internal_GenericArrayOps$IntArrayOps$ = new $TypeData().initClass($c_ju_internal_GenericArrayOps$IntArrayOps$, "java.util.internal.GenericArrayOps$IntArrayOps$", ({
  ju_internal_GenericArrayOps$IntArrayOps$: 1,
  ju_internal_GenericArrayOps$ArrayOps: 1,
  ju_internal_GenericArrayOps$ArrayCreateOps: 1,
  ju_Comparator: 1
}));
var $n_ju_internal_GenericArrayOps$IntArrayOps$;
function $m_ju_internal_GenericArrayOps$IntArrayOps$() {
  if ((!$n_ju_internal_GenericArrayOps$IntArrayOps$)) {
    $n_ju_internal_GenericArrayOps$IntArrayOps$ = new $c_ju_internal_GenericArrayOps$IntArrayOps$();
  }
  return $n_ju_internal_GenericArrayOps$IntArrayOps$;
}
function $ct_sc_AbstractIterator__($thiz) {
  $ct_O__($thiz);
  $f_sc_IterableOnce__$init$__V($thiz);
  $f_sc_IterableOnceOps__$init$__V($thiz);
  $f_sc_Iterator__$init$__V($thiz);
  return $thiz;
}
/** @constructor */
function $c_sc_AbstractIterator() {
}
$c_sc_AbstractIterator.prototype = new $h_O();
$c_sc_AbstractIterator.prototype.constructor = $c_sc_AbstractIterator;
/** @constructor */
function $h_sc_AbstractIterator() {
}
$h_sc_AbstractIterator.prototype = $c_sc_AbstractIterator.prototype;
$c_sc_AbstractIterator.prototype.knownSize__I = (function() {
  return $f_sc_IterableOnce__knownSize__I(this);
});
$c_sc_AbstractIterator.prototype.mkString__T__T__T__T = (function(start, sep, end) {
  return $f_sc_IterableOnceOps__mkString__T__T__T__T(this, start, sep, end);
});
$c_sc_AbstractIterator.prototype.addString__scm_StringBuilder__T__T__T__scm_StringBuilder = (function(b, start, sep, end) {
  return $f_sc_IterableOnceOps__addString__scm_StringBuilder__T__T__T__scm_StringBuilder(this, b, start, sep, end);
});
$c_sc_AbstractIterator.prototype.iterator__sc_Iterator = (function() {
  return $f_sc_Iterator__iterator__sc_Iterator(this);
});
$c_sc_AbstractIterator.prototype.isEmpty__Z = (function() {
  return $f_sc_Iterator__isEmpty__Z(this);
});
$c_sc_AbstractIterator.prototype.toString__T = (function() {
  return $f_sc_Iterator__toString__T(this);
});
/** @constructor */
function $c_sc_Iterable$() {
  this.sc_IterableFactory$Delegate__f_delegate = null;
  $ct_sc_IterableFactory$Delegate__sc_IterableFactory__(this, $m_sci_Iterable$());
  $n_sc_Iterable$ = this;
}
$c_sc_Iterable$.prototype = new $h_sc_IterableFactory$Delegate();
$c_sc_Iterable$.prototype.constructor = $c_sc_Iterable$;
/** @constructor */
function $h_sc_Iterable$() {
}
$h_sc_Iterable$.prototype = $c_sc_Iterable$.prototype;
var $d_sc_Iterable$ = new $TypeData().initClass($c_sc_Iterable$, "scala.collection.Iterable$", ({
  sc_Iterable$: 1,
  sc_IterableFactory$Delegate: 1,
  Ljava_io_Serializable: 1,
  sc_IterableFactory: 1
}));
var $n_sc_Iterable$;
function $m_sc_Iterable$() {
  if ((!$n_sc_Iterable$)) {
    $n_sc_Iterable$ = new $c_sc_Iterable$();
  }
  return $n_sc_Iterable$;
}
function $f_sc_IterableFactoryDefaults__$init$__V($thiz) {
}
function $ct_sc_SeqFactory$Delegate__sc_SeqFactory__($thiz, delegate) {
  $thiz.sc_SeqFactory$Delegate__f_delegate = delegate;
  $ct_O__($thiz);
  $f_sc_IterableFactory__$init$__V($thiz);
  $f_sc_SeqFactory__$init$__V($thiz);
  return $thiz;
}
/** @constructor */
function $c_sc_SeqFactory$Delegate() {
  this.sc_SeqFactory$Delegate__f_delegate = null;
}
$c_sc_SeqFactory$Delegate.prototype = new $h_O();
$c_sc_SeqFactory$Delegate.prototype.constructor = $c_sc_SeqFactory$Delegate;
/** @constructor */
function $h_sc_SeqFactory$Delegate() {
}
$h_sc_SeqFactory$Delegate.prototype = $c_sc_SeqFactory$Delegate.prototype;
function $f_sc_SeqOps__$init$__V($thiz) {
}
function $f_sc_SeqOps__isEmpty__Z($thiz) {
  return ($thiz.lengthCompare__I__I(0) === 0);
}
function $f_sc_StrictOptimizedIterableOps__$init$__V($thiz) {
}
function $f_sc_StrictOptimizedSeqFactory__$init$__V($thiz) {
}
/** @constructor */
function $c_sci_Iterable$() {
  this.sc_IterableFactory$Delegate__f_delegate = null;
  $ct_sc_IterableFactory$Delegate__sc_IterableFactory__(this, $m_sci_List$());
  $n_sci_Iterable$ = this;
}
$c_sci_Iterable$.prototype = new $h_sc_IterableFactory$Delegate();
$c_sci_Iterable$.prototype.constructor = $c_sci_Iterable$;
/** @constructor */
function $h_sci_Iterable$() {
}
$h_sci_Iterable$.prototype = $c_sci_Iterable$.prototype;
var $d_sci_Iterable$ = new $TypeData().initClass($c_sci_Iterable$, "scala.collection.immutable.Iterable$", ({
  sci_Iterable$: 1,
  sc_IterableFactory$Delegate: 1,
  Ljava_io_Serializable: 1,
  sc_IterableFactory: 1
}));
var $n_sci_Iterable$;
function $m_sci_Iterable$() {
  if ((!$n_sci_Iterable$)) {
    $n_sci_Iterable$ = new $c_sci_Iterable$();
  }
  return $n_sci_Iterable$;
}
/** @constructor */
function $c_sci_LazyList$() {
  this.sci_LazyList$__f_scala$collection$immutable$LazyList$$$Empty = null;
  this.sci_LazyList$__f__tailUpdater$lzy1 = null;
  this.sci_LazyList$__f__tailUpdaterbitmap$1 = false;
  this.sci_LazyList$__f_scala$collection$immutable$LazyList$$$anyToMarker = null;
  $ct_O__(this);
  $n_sci_LazyList$ = this;
  $f_sc_IterableFactory__$init$__V(this);
  $f_sc_SeqFactory__$init$__V(this);
  this.sci_LazyList$__f_scala$collection$immutable$LazyList$$$Empty = new $c_sci_LazyList($m_sci_LazyList$EmptyMarker$());
  this.sci_LazyList$__f_scala$collection$immutable$LazyList$$$anyToMarker = new $c_sr_AbstractFunction1_$$Lambda$7afc3dd0acc1681fb022ef921c83979087aaa919(((_$9$2) => {
    var _$9 = _$9$2;
    return $s_sr_Statics__pfMarker__O();
  }));
}
$c_sci_LazyList$.prototype = new $h_O();
$c_sci_LazyList$.prototype.constructor = $c_sci_LazyList$;
/** @constructor */
function $h_sci_LazyList$() {
}
$h_sci_LazyList$.prototype = $c_sci_LazyList$.prototype;
$c_sci_LazyList$.prototype.scala$collection$immutable$LazyList$$$_tailUpdater__sci_LazyListBase$TailUpdater = (function() {
  if ((!this.sci_LazyList$__f__tailUpdaterbitmap$1)) {
    this.sci_LazyList$__f__tailUpdater$lzy1 = $n(this.sci_LazyList$__f_scala$collection$immutable$LazyList$$$Empty).makeTailUpdater__sci_LazyListBase$TailUpdater();
    this.sci_LazyList$__f__tailUpdaterbitmap$1 = true;
  }
  return this.sci_LazyList$__f__tailUpdater$lzy1;
});
$c_sci_LazyList$.prototype.scala$collection$immutable$LazyList$$$newLL__F0__sci_LazyList = (function(state) {
  return new $c_sci_LazyList(state);
});
$c_sci_LazyList$.prototype.scala$collection$immutable$LazyList$$$dropImpl__sci_LazyList__I__sci_LazyList = (function(ll, n) {
  var restRef = $s_sr_ObjectRef__create__O__sr_ObjectRef(ll);
  var iRef = $s_sr_IntRef__create__I__sr_IntRef(n);
  return this.scala$collection$immutable$LazyList$$$newLL__F0__sci_LazyList(new $c_sr_AbstractFunction0_$$Lambda$07eded5776954a9c145e92c329afd52873ad179c(((restRef$4, iRef$1) => (() => {
    var rest = $as_sci_LazyList($n(restRef$4).sr_ObjectRef__f_elem);
    var i = $n(iRef$1).sr_IntRef__f_elem;
    while (((i > 0) && (!$n(rest).isEmpty__Z()))) {
      rest = $n(rest).tail__sci_LazyList();
      $n(restRef$4).sr_ObjectRef__f_elem = rest;
      i = ((i - 1) | 0);
      $n(iRef$1).sr_IntRef__f_elem = i;
    }
    return rest;
  }))(restRef, iRef)));
});
var $d_sci_LazyList$ = new $TypeData().initClass($c_sci_LazyList$, "scala.collection.immutable.LazyList$", ({
  sci_LazyList$: 1,
  Ljava_io_Serializable: 1,
  sc_IterableFactory: 1,
  sc_SeqFactory: 1
}));
var $n_sci_LazyList$;
function $m_sci_LazyList$() {
  if ((!$n_sci_LazyList$)) {
    $n_sci_LazyList$ = new $c_sci_LazyList$();
  }
  return $n_sci_LazyList$;
}
/** @constructor */
function $c_sci_Stream$() {
  $ct_O__(this);
  $n_sci_Stream$ = this;
  $f_sc_IterableFactory__$init$__V(this);
  $f_sc_SeqFactory__$init$__V(this);
}
$c_sci_Stream$.prototype = new $h_O();
$c_sci_Stream$.prototype.constructor = $c_sci_Stream$;
/** @constructor */
function $h_sci_Stream$() {
}
$h_sci_Stream$.prototype = $c_sci_Stream$.prototype;
var $d_sci_Stream$ = new $TypeData().initClass($c_sci_Stream$, "scala.collection.immutable.Stream$", ({
  sci_Stream$: 1,
  Ljava_io_Serializable: 1,
  sc_IterableFactory: 1,
  sc_SeqFactory: 1
}));
var $n_sci_Stream$;
function $m_sci_Stream$() {
  if ((!$n_sci_Stream$)) {
    $n_sci_Stream$ = new $c_sci_Stream$();
  }
  return $n_sci_Stream$;
}
class $c_jl_ArithmeticException extends $c_jl_RuntimeException {
  constructor(s) {
    super();
    $ct_jl_RuntimeException__T__(this, s);
  }
}
var $d_jl_ArithmeticException = new $TypeData().initClass($c_jl_ArithmeticException, "java.lang.ArithmeticException", ({
  jl_ArithmeticException: 1,
  jl_RuntimeException: 1,
  jl_Exception: 1,
  jl_Throwable: 1,
  Ljava_io_Serializable: 1
}));
class $c_jl_ArrayStoreException extends $c_jl_RuntimeException {
  constructor(s) {
    super();
    $ct_jl_RuntimeException__T__(this, s);
  }
}
var $d_jl_ArrayStoreException = new $TypeData().initClass($c_jl_ArrayStoreException, "java.lang.ArrayStoreException", ({
  jl_ArrayStoreException: 1,
  jl_RuntimeException: 1,
  jl_Exception: 1,
  jl_Throwable: 1,
  Ljava_io_Serializable: 1
}));
function $f_jl_Byte__byteValue__B($thiz) {
  return $uB($thiz);
}
function $f_jl_Byte__hashCode__I($thiz) {
  return $f_jl_Byte__byteValue__B($thiz);
}
function $f_jl_Byte__toString__T($thiz) {
  return $n($m_jl_Byte$()).toString__B__T($f_jl_Byte__byteValue__B($thiz));
}
var $d_jl_Byte = new $TypeData().initClass(0, "java.lang.Byte", ({
  jl_Byte: 1,
  jl_Number: 1,
  Ljava_io_Serializable: 1,
  jl_Comparable: 1,
  jl_constant_Constable: 1
}), ((x) => $isByte(x)));
class $c_jl_ClassCastException extends $c_jl_RuntimeException {
  constructor(s) {
    super();
    $ct_jl_RuntimeException__T__(this, s);
  }
}
var $d_jl_ClassCastException = new $TypeData().initClass($c_jl_ClassCastException, "java.lang.ClassCastException", ({
  jl_ClassCastException: 1,
  jl_RuntimeException: 1,
  jl_Exception: 1,
  jl_Throwable: 1,
  Ljava_io_Serializable: 1
}));
function $ct_jl_IllegalArgumentException__T__jl_Throwable__($thiz, s, e) {
  $ct_jl_RuntimeException__T__jl_Throwable__($thiz, s, e);
  return $thiz;
}
function $ct_jl_IllegalArgumentException__T__($thiz, s) {
  $ct_jl_IllegalArgumentException__T__jl_Throwable__($thiz, s, null);
  return $thiz;
}
class $c_jl_IllegalArgumentException extends $c_jl_RuntimeException {
}
var $d_jl_IllegalArgumentException = new $TypeData().initClass($c_jl_IllegalArgumentException, "java.lang.IllegalArgumentException", ({
  jl_IllegalArgumentException: 1,
  jl_RuntimeException: 1,
  jl_Exception: 1,
  jl_Throwable: 1,
  Ljava_io_Serializable: 1
}));
function $ct_jl_IndexOutOfBoundsException__T__($thiz, s) {
  $ct_jl_RuntimeException__T__($thiz, s);
  return $thiz;
}
function $ct_jl_IndexOutOfBoundsException__I__($thiz, index) {
  $ct_jl_IndexOutOfBoundsException__T__($thiz, ("Index out of range: " + index));
  return $thiz;
}
class $c_jl_IndexOutOfBoundsException extends $c_jl_RuntimeException {
}
var $d_jl_IndexOutOfBoundsException = new $TypeData().initClass($c_jl_IndexOutOfBoundsException, "java.lang.IndexOutOfBoundsException", ({
  jl_IndexOutOfBoundsException: 1,
  jl_RuntimeException: 1,
  jl_Exception: 1,
  jl_Throwable: 1,
  Ljava_io_Serializable: 1
}));
function $ct_jl_NegativeArraySizeException__T__($thiz, s) {
  $ct_jl_RuntimeException__T__($thiz, s);
  return $thiz;
}
function $ct_jl_NegativeArraySizeException__($thiz) {
  $ct_jl_NegativeArraySizeException__T__($thiz, null);
  return $thiz;
}
class $c_jl_NegativeArraySizeException extends $c_jl_RuntimeException {
}
var $d_jl_NegativeArraySizeException = new $TypeData().initClass($c_jl_NegativeArraySizeException, "java.lang.NegativeArraySizeException", ({
  jl_NegativeArraySizeException: 1,
  jl_RuntimeException: 1,
  jl_Exception: 1,
  jl_Throwable: 1,
  Ljava_io_Serializable: 1
}));
function $ct_jl_NullPointerException__T__($thiz, s) {
  $ct_jl_RuntimeException__T__($thiz, s);
  return $thiz;
}
function $ct_jl_NullPointerException__($thiz) {
  $ct_jl_NullPointerException__T__($thiz, null);
  return $thiz;
}
class $c_jl_NullPointerException extends $c_jl_RuntimeException {
}
var $d_jl_NullPointerException = new $TypeData().initClass($c_jl_NullPointerException, "java.lang.NullPointerException", ({
  jl_NullPointerException: 1,
  jl_RuntimeException: 1,
  jl_Exception: 1,
  jl_Throwable: 1,
  Ljava_io_Serializable: 1
}));
function $as_jl_SecurityException(obj) {
  return ((false || (obj === null)) ? obj : $throwClassCastException(obj, "java.lang.SecurityException"));
}
function $isArrayOf_jl_SecurityException(obj, depth) {
  return (!(!(((obj && obj.$classData) && (obj.$classData.arrayDepth === depth)) && obj.$classData.arrayBase.ancestors.jl_SecurityException)));
}
function $asArrayOf_jl_SecurityException(obj, depth) {
  return (($isArrayOf_jl_SecurityException(obj, depth) || (obj === null)) ? obj : $throwArrayCastException(obj, "Ljava.lang.SecurityException;", depth));
}
function $f_jl_Short__shortValue__S($thiz) {
  return $uS($thiz);
}
function $f_jl_Short__hashCode__I($thiz) {
  return $f_jl_Short__shortValue__S($thiz);
}
function $f_jl_Short__toString__T($thiz) {
  return $n($m_jl_Short$()).toString__S__T($f_jl_Short__shortValue__S($thiz));
}
var $d_jl_Short = new $TypeData().initClass(0, "java.lang.Short", ({
  jl_Short: 1,
  jl_Number: 1,
  Ljava_io_Serializable: 1,
  jl_Comparable: 1,
  jl_constant_Constable: 1
}), ((x) => $isShort(x)));
function $ct_jl_UnsupportedOperationException__T__jl_Throwable__($thiz, s, e) {
  $ct_jl_RuntimeException__T__jl_Throwable__($thiz, s, e);
  return $thiz;
}
function $ct_jl_UnsupportedOperationException__T__($thiz, s) {
  $ct_jl_UnsupportedOperationException__T__jl_Throwable__($thiz, s, null);
  return $thiz;
}
class $c_jl_UnsupportedOperationException extends $c_jl_RuntimeException {
}
var $d_jl_UnsupportedOperationException = new $TypeData().initClass($c_jl_UnsupportedOperationException, "java.lang.UnsupportedOperationException", ({
  jl_UnsupportedOperationException: 1,
  jl_RuntimeException: 1,
  jl_Exception: 1,
  jl_Throwable: 1,
  Ljava_io_Serializable: 1
}));
class $c_ju_NoSuchElementException extends $c_jl_RuntimeException {
  constructor(s) {
    super();
    $ct_jl_RuntimeException__T__(this, s);
  }
}
var $d_ju_NoSuchElementException = new $TypeData().initClass($c_ju_NoSuchElementException, "java.util.NoSuchElementException", ({
  ju_NoSuchElementException: 1,
  jl_RuntimeException: 1,
  jl_Exception: 1,
  jl_Throwable: 1,
  Ljava_io_Serializable: 1
}));
function $ct_Lorg_scalajs_linker_runtime_UndefinedBehaviorError__T__jl_Throwable__($thiz, message, cause) {
  $ct_jl_VirtualMachineError__T__jl_Throwable__($thiz, message, cause);
  return $thiz;
}
function $ct_Lorg_scalajs_linker_runtime_UndefinedBehaviorError__jl_Throwable__($thiz, cause) {
  $ct_Lorg_scalajs_linker_runtime_UndefinedBehaviorError__T__jl_Throwable__($thiz, ((cause === null) ? null : $n(cause).toString__T()), cause);
  return $thiz;
}
class $c_Lorg_scalajs_linker_runtime_UndefinedBehaviorError extends $c_jl_VirtualMachineError {
}
var $d_Lorg_scalajs_linker_runtime_UndefinedBehaviorError = new $TypeData().initClass($c_Lorg_scalajs_linker_runtime_UndefinedBehaviorError, "org.scalajs.linker.runtime.UndefinedBehaviorError", ({
  Lorg_scalajs_linker_runtime_UndefinedBehaviorError: 1,
  jl_VirtualMachineError: 1,
  jl_Error: 1,
  jl_Throwable: 1,
  Ljava_io_Serializable: 1
}));
function $p_s_MatchError__objString__T($thiz) {
  if ((!$thiz.s_MatchError__f_objStringbitmap$1)) {
    if (($thiz.s_MatchError__f_obj === null)) {
      var $x_1 = "null";
    } else {
      var cls = $n($m_sr_ScalaRunTime$()).anyClass__O__jl_Class($thiz.s_MatchError__f_obj);
      var ofClass = ((cls === null) ? "of a JS class" : ("of class " + $n(cls).getName__T()));
      try {
        var $x_1 = (((("" + $thiz.s_MatchError__f_obj) + " (") + ofClass) + ")");
      } catch (e) {
        var e$2 = ((e instanceof $c_jl_Throwable) ? e : new $c_sjs_js_JavaScriptException(e));
        var $x_1 = ("an instance " + ofClass);
      }
    }
    $thiz.s_MatchError__f_objString$lzy1 = $x_1;
    $thiz.s_MatchError__f_objStringbitmap$1 = true;
  }
  return $thiz.s_MatchError__f_objString$lzy1;
}
class $c_s_MatchError extends $c_jl_RuntimeException {
  constructor(obj) {
    super();
    this.s_MatchError__f_obj = null;
    this.s_MatchError__f_objString$lzy1 = null;
    this.s_MatchError__f_objStringbitmap$1 = false;
    this.s_MatchError__f_obj = obj;
    $ct_jl_RuntimeException__(this);
  }
  getMessage__T() {
    return $p_s_MatchError__objString__T(this);
  }
}
var $d_s_MatchError = new $TypeData().initClass($c_s_MatchError, "scala.MatchError", ({
  s_MatchError: 1,
  jl_RuntimeException: 1,
  jl_Exception: 1,
  jl_Throwable: 1,
  Ljava_io_Serializable: 1
}));
function $ct_s_Option__($thiz) {
  $ct_O__($thiz);
  $f_sc_IterableOnce__$init$__V($thiz);
  $f_s_Product__$init$__V($thiz);
  return $thiz;
}
/** @constructor */
function $c_s_Option() {
}
$c_s_Option.prototype = new $h_O();
$c_s_Option.prototype.constructor = $c_s_Option;
/** @constructor */
function $h_s_Option() {
}
$h_s_Option.prototype = $c_s_Option.prototype;
$c_s_Option.prototype.productIterator__sc_Iterator = (function() {
  return $f_s_Product__productIterator__sc_Iterator(this);
});
$c_s_Option.prototype.isEmpty__Z = (function() {
  return (this === $m_s_None$());
});
$c_s_Option.prototype.knownSize__I = (function() {
  return (this.isEmpty__Z() ? 0 : 1);
});
$c_s_Option.prototype.forall__F1__Z = (function(p) {
  return (this.isEmpty__Z() || $uZ($n(p).apply__O__O(this.get__O())));
});
$c_s_Option.prototype.iterator__sc_Iterator = (function() {
  return (this.isEmpty__Z() ? $n($m_sc_Iterator$()).empty__sc_Iterator() : $n($m_sc_Iterator$()).single__O__sc_Iterator(this.get__O()));
});
/** @constructor */
function $c_s_Product$$anon$1(outer) {
  this.s_Product$$anon$1__f_c = 0;
  this.s_Product$$anon$1__f_cmax = 0;
  this.s_Product$$anon$1__f_$outer = null;
  if ((outer === null)) {
    throw $ct_jl_NullPointerException__(new $c_jl_NullPointerException());
  }
  this.s_Product$$anon$1__f_$outer = outer;
  $ct_sc_AbstractIterator__(this);
  this.s_Product$$anon$1__f_c = 0;
  this.s_Product$$anon$1__f_cmax = $n(outer).productArity__I();
}
$c_s_Product$$anon$1.prototype = new $h_sc_AbstractIterator();
$c_s_Product$$anon$1.prototype.constructor = $c_s_Product$$anon$1;
/** @constructor */
function $h_s_Product$$anon$1() {
}
$h_s_Product$$anon$1.prototype = $c_s_Product$$anon$1.prototype;
$c_s_Product$$anon$1.prototype.hasNext__Z = (function() {
  return (this.s_Product$$anon$1__f_c < this.s_Product$$anon$1__f_cmax);
});
$c_s_Product$$anon$1.prototype.next__O = (function() {
  var result = $n(this.s_Product$$anon$1__f_$outer).productElement__I__O(this.s_Product$$anon$1__f_c);
  this.s_Product$$anon$1__f_c = ((this.s_Product$$anon$1__f_c + 1) | 0);
  return result;
});
var $d_s_Product$$anon$1 = new $TypeData().initClass($c_s_Product$$anon$1, "scala.Product$$anon$1", ({
  s_Product$$anon$1: 1,
  sc_AbstractIterator: 1,
  sc_IterableOnce: 1,
  sc_IterableOnceOps: 1,
  sc_Iterator: 1
}));
/** @constructor */
function $c_T2(_1, _2) {
  this.T2__f__1 = null;
  this.T2__f__2 = null;
  this.T2__f__1 = _1;
  this.T2__f__2 = _2;
  $ct_O__(this);
  $f_s_Product__$init$__V(this);
  $f_s_Product2__$init$__V(this);
}
$c_T2.prototype = new $h_O();
$c_T2.prototype.constructor = $c_T2;
/** @constructor */
function $h_T2() {
}
$h_T2.prototype = $c_T2.prototype;
$c_T2.prototype.productArity__I = (function() {
  return $f_s_Product2__productArity__I(this);
});
$c_T2.prototype.productElement__I__O = (function(n) {
  return $f_s_Product2__productElement__I__O(this, n);
});
$c_T2.prototype._1__O = (function() {
  return this.T2__f__1;
});
$c_T2.prototype._2__O = (function() {
  return this.T2__f__2;
});
$c_T2.prototype.toString__T = (function() {
  return (((("(" + this._1__O()) + ",") + this._2__O()) + ")");
});
$c_T2.prototype.productPrefix__T = (function() {
  return "Tuple2";
});
$c_T2.prototype.productIterator__sc_Iterator = (function() {
  return $n($m_sr_ScalaRunTime$()).typedProductIterator__s_Product__sc_Iterator(this);
});
$c_T2.prototype.hashCode__I = (function() {
  return $n($m_s_util_hashing_MurmurHash3$()).productHash__s_Product__I__Z__I(this, (-116390334), true);
});
var $d_T2 = new $TypeData().initClass($c_T2, "scala.Tuple2", ({
  T2: 1,
  s_Product2: 1,
  s_Product: 1,
  s_Equals: 1,
  Ljava_io_Serializable: 1
}));
function $f_sc_IndexedSeqOps__$init$__V($thiz) {
}
function $f_sc_IndexedSeqOps__iterator__sc_Iterator($thiz) {
  return $n($thiz.view__sc_IndexedSeqView()).iterator__sc_Iterator();
}
function $f_sc_IndexedSeqOps__view__sc_IndexedSeqView($thiz) {
  return new $c_sc_IndexedSeqView$Id($thiz);
}
function $f_sc_IndexedSeqOps__lengthCompare__I__I($thiz, len) {
  return $s_jl_Integer__compare__I__I__I($thiz.length__I(), len);
}
function $f_sc_IndexedSeqOps__knownSize__I($thiz) {
  return $thiz.length__I();
}
function $f_sc_Iterable__$init$__V($thiz) {
}
function $f_sc_Iterable__coll__sc_Iterable($thiz) {
  return $thiz;
}
function $f_sc_Iterable__className__T($thiz) {
  return $thiz.stringPrefix__T();
}
function $f_sc_Iterable__toString__T($thiz) {
  return $thiz.mkString__T__T__T__T(($thiz.className__T() + "("), ", ", ")");
}
/** @constructor */
function $c_sc_Iterator$$anon$19() {
  $ct_sc_AbstractIterator__(this);
}
$c_sc_Iterator$$anon$19.prototype = new $h_sc_AbstractIterator();
$c_sc_Iterator$$anon$19.prototype.constructor = $c_sc_Iterator$$anon$19;
/** @constructor */
function $h_sc_Iterator$$anon$19() {
}
$h_sc_Iterator$$anon$19.prototype = $c_sc_Iterator$$anon$19.prototype;
$c_sc_Iterator$$anon$19.prototype.hasNext__Z = (function() {
  return false;
});
$c_sc_Iterator$$anon$19.prototype.next__E = (function() {
  throw new $c_ju_NoSuchElementException("next on empty iterator");
});
$c_sc_Iterator$$anon$19.prototype.knownSize__I = (function() {
  return 0;
});
$c_sc_Iterator$$anon$19.prototype.next__O = (function() {
  this.next__E();
});
var $d_sc_Iterator$$anon$19 = new $TypeData().initClass($c_sc_Iterator$$anon$19, "scala.collection.Iterator$$anon$19", ({
  sc_Iterator$$anon$19: 1,
  sc_AbstractIterator: 1,
  sc_IterableOnce: 1,
  sc_IterableOnceOps: 1,
  sc_Iterator: 1
}));
/** @constructor */
function $c_sc_Iterator$$anon$20(a$2) {
  this.sc_Iterator$$anon$20__f_a$1 = null;
  this.sc_Iterator$$anon$20__f_consumed = false;
  this.sc_Iterator$$anon$20__f_a$1 = a$2;
  $ct_sc_AbstractIterator__(this);
  this.sc_Iterator$$anon$20__f_consumed = false;
}
$c_sc_Iterator$$anon$20.prototype = new $h_sc_AbstractIterator();
$c_sc_Iterator$$anon$20.prototype.constructor = $c_sc_Iterator$$anon$20;
/** @constructor */
function $h_sc_Iterator$$anon$20() {
}
$h_sc_Iterator$$anon$20.prototype = $c_sc_Iterator$$anon$20.prototype;
$c_sc_Iterator$$anon$20.prototype.hasNext__Z = (function() {
  return (!this.sc_Iterator$$anon$20__f_consumed);
});
$c_sc_Iterator$$anon$20.prototype.next__O = (function() {
  if (this.sc_Iterator$$anon$20__f_consumed) {
    return $n($n($m_sc_Iterator$()).empty__sc_Iterator()).next__O();
  } else {
    this.sc_Iterator$$anon$20__f_consumed = true;
    return this.sc_Iterator$$anon$20__f_a$1;
  }
});
var $d_sc_Iterator$$anon$20 = new $TypeData().initClass($c_sc_Iterator$$anon$20, "scala.collection.Iterator$$anon$20", ({
  sc_Iterator$$anon$20: 1,
  sc_AbstractIterator: 1,
  sc_IterableOnce: 1,
  sc_IterableOnceOps: 1,
  sc_Iterator: 1
}));
function $f_sc_LinearSeqOps__$init$__V($thiz) {
}
function $f_sc_LinearSeqOps__length__I($thiz) {
  var these = $as_sc_LinearSeq($thiz.coll__O());
  var len = 0;
  while ($n(these).nonEmpty__Z()) {
    len = ((len + 1) | 0);
    these = $as_sc_LinearSeq($n(these).tail__O());
  }
  return len;
}
function $f_sc_LinearSeqOps__lengthCompare__I__I($thiz, len) {
  return ((len < 0) ? 1 : $p_sc_LinearSeqOps__loop$1__I__I__sc_LinearSeq__I($thiz, len, 0, $as_sc_LinearSeq($thiz.coll__O())));
}
function $f_sc_LinearSeqOps__apply__I__O($thiz, n) {
  if ((n < 0)) {
    throw $ct_jl_IndexOutOfBoundsException__T__(new $c_jl_IndexOutOfBoundsException(), $f_jl_Integer__toString__T(n));
  }
  var skipped = $as_sc_LinearSeq($thiz.drop__I__O(n));
  if ($n(skipped).isEmpty__Z()) {
    throw $ct_jl_IndexOutOfBoundsException__T__(new $c_jl_IndexOutOfBoundsException(), $f_jl_Integer__toString__T(n));
  }
  return $n(skipped).head__O();
}
function $p_sc_LinearSeqOps__loop$1__I__I__sc_LinearSeq__I($thiz, len$1, i, xs) {
  var xs$tailLocal1 = xs;
  var i$tailLocal1 = i;
  while (true) {
    if ((i$tailLocal1 === len$1)) {
      return ($n(xs$tailLocal1).isEmpty__Z() ? 0 : 1);
    } else if ($n(xs$tailLocal1).isEmpty__Z()) {
      return (-1);
    } else {
      var i$tailLocal1$tmp1 = ((i$tailLocal1 + 1) | 0);
      var xs$tailLocal1$tmp1 = $as_sc_LinearSeq($n(xs$tailLocal1).tail__O());
      i$tailLocal1 = i$tailLocal1$tmp1;
      xs$tailLocal1 = xs$tailLocal1$tmp1;
    }
  }
}
/** @constructor */
function $c_sci_IndexedSeq$() {
  this.sc_SeqFactory$Delegate__f_delegate = null;
  $ct_sc_SeqFactory$Delegate__sc_SeqFactory__(this, $m_sci_Vector$());
  $n_sci_IndexedSeq$ = this;
}
$c_sci_IndexedSeq$.prototype = new $h_sc_SeqFactory$Delegate();
$c_sci_IndexedSeq$.prototype.constructor = $c_sci_IndexedSeq$;
/** @constructor */
function $h_sci_IndexedSeq$() {
}
$h_sci_IndexedSeq$.prototype = $c_sci_IndexedSeq$.prototype;
var $d_sci_IndexedSeq$ = new $TypeData().initClass($c_sci_IndexedSeq$, "scala.collection.immutable.IndexedSeq$", ({
  sci_IndexedSeq$: 1,
  sc_SeqFactory$Delegate: 1,
  Ljava_io_Serializable: 1,
  sc_IterableFactory: 1,
  sc_SeqFactory: 1
}));
var $n_sci_IndexedSeq$;
function $m_sci_IndexedSeq$() {
  if ((!$n_sci_IndexedSeq$)) {
    $n_sci_IndexedSeq$ = new $c_sci_IndexedSeq$();
  }
  return $n_sci_IndexedSeq$;
}
function $p_sci_LazyList$LazyIterator__lazyList__sci_LazyList($thiz) {
  return $thiz.sci_LazyList$LazyIterator__f_lazyList;
}
function $p_sci_LazyList$LazyIterator__lazyList_$eq__sci_LazyList__V($thiz, x$0) {
  $thiz.sci_LazyList$LazyIterator__f_lazyList = x$0;
}
/** @constructor */
function $c_sci_LazyList$LazyIterator(lazyList) {
  this.sci_LazyList$LazyIterator__f_lazyList = null;
  this.sci_LazyList$LazyIterator__f_lazyList = lazyList;
  $ct_sc_AbstractIterator__(this);
}
$c_sci_LazyList$LazyIterator.prototype = new $h_sc_AbstractIterator();
$c_sci_LazyList$LazyIterator.prototype.constructor = $c_sci_LazyList$LazyIterator;
/** @constructor */
function $h_sci_LazyList$LazyIterator() {
}
$h_sci_LazyList$LazyIterator.prototype = $c_sci_LazyList$LazyIterator.prototype;
$c_sci_LazyList$LazyIterator.prototype.hasNext__Z = (function() {
  return (!$n($p_sci_LazyList$LazyIterator__lazyList__sci_LazyList(this)).isEmpty__Z());
});
$c_sci_LazyList$LazyIterator.prototype.next__O = (function() {
  if ($n($p_sci_LazyList$LazyIterator__lazyList__sci_LazyList(this)).isEmpty__Z()) {
    return $n($n($m_sc_Iterator$()).empty__sc_Iterator()).next__O();
  } else {
    var res = $n($p_sci_LazyList$LazyIterator__lazyList__sci_LazyList(this)).head__O();
    $p_sci_LazyList$LazyIterator__lazyList_$eq__sci_LazyList__V(this, $n($p_sci_LazyList$LazyIterator__lazyList__sci_LazyList(this)).tail__sci_LazyList());
    return res;
  }
});
var $d_sci_LazyList$LazyIterator = new $TypeData().initClass($c_sci_LazyList$LazyIterator, "scala.collection.immutable.LazyList$LazyIterator", ({
  sci_LazyList$LazyIterator: 1,
  sc_AbstractIterator: 1,
  sc_IterableOnce: 1,
  sc_IterableOnceOps: 1,
  sc_Iterator: 1
}));
/** @constructor */
function $c_sci_List$() {
  this.sci_List$__f_scala$collection$immutable$List$$$TupleOfNil = null;
  this.sci_List$__f_partialNotApplied = null;
  $ct_O__(this);
  $n_sci_List$ = this;
  $f_sc_IterableFactory__$init$__V(this);
  $f_sc_SeqFactory__$init$__V(this);
  $f_sc_StrictOptimizedSeqFactory__$init$__V(this);
  this.sci_List$__f_scala$collection$immutable$List$$$TupleOfNil = $n($m_T2$()).apply__O__O__T2($m_sci_Nil$(), $m_sci_Nil$());
  this.sci_List$__f_partialNotApplied = new $c_sci_List$$anon$1();
}
$c_sci_List$.prototype = new $h_O();
$c_sci_List$.prototype.constructor = $c_sci_List$;
/** @constructor */
function $h_sci_List$() {
}
$h_sci_List$.prototype = $c_sci_List$.prototype;
var $d_sci_List$ = new $TypeData().initClass($c_sci_List$, "scala.collection.immutable.List$", ({
  sci_List$: 1,
  Ljava_io_Serializable: 1,
  sc_IterableFactory: 1,
  sc_SeqFactory: 1,
  sc_StrictOptimizedSeqFactory: 1
}));
var $n_sci_List$;
function $m_sci_List$() {
  if ((!$n_sci_List$)) {
    $n_sci_List$ = new $c_sci_List$();
  }
  return $n_sci_List$;
}
/** @constructor */
function $c_sci_Seq$() {
  this.sc_SeqFactory$Delegate__f_delegate = null;
  $ct_sc_SeqFactory$Delegate__sc_SeqFactory__(this, $m_sci_List$());
  $n_sci_Seq$ = this;
}
$c_sci_Seq$.prototype = new $h_sc_SeqFactory$Delegate();
$c_sci_Seq$.prototype.constructor = $c_sci_Seq$;
/** @constructor */
function $h_sci_Seq$() {
}
$h_sci_Seq$.prototype = $c_sci_Seq$.prototype;
var $d_sci_Seq$ = new $TypeData().initClass($c_sci_Seq$, "scala.collection.immutable.Seq$", ({
  sci_Seq$: 1,
  sc_SeqFactory$Delegate: 1,
  Ljava_io_Serializable: 1,
  sc_IterableFactory: 1,
  sc_SeqFactory: 1
}));
var $n_sci_Seq$;
function $m_sci_Seq$() {
  if ((!$n_sci_Seq$)) {
    $n_sci_Seq$ = new $c_sci_Seq$();
  }
  return $n_sci_Seq$;
}
/** @constructor */
function $c_sci_Vector$() {
  this.sci_Vector$__f_scala$collection$immutable$Vector$$$defaultApplyPreferredMaxLength = 0;
  this.sci_Vector$__f_scala$collection$immutable$Vector$$$emptyIterator = null;
  $ct_O__(this);
  $n_sci_Vector$ = this;
  $f_sc_IterableFactory__$init$__V(this);
  $f_sc_SeqFactory__$init$__V(this);
  $f_sc_StrictOptimizedSeqFactory__$init$__V(this);
  try {
    var $x_1 = $n($m_sc_StringOps$()).toInt$extension__T__I($s_jl_System__getProperty__T__T__T("scala.collection.immutable.Vector.defaultApplyPreferredMaxLength", "250"));
  } catch (e) {
    if (false) {
      var $x_1 = 250;
    } else {
      var $x_1;
      throw e;
    }
  }
  this.sci_Vector$__f_scala$collection$immutable$Vector$$$defaultApplyPreferredMaxLength = $x_1;
  this.sci_Vector$__f_scala$collection$immutable$Vector$$$emptyIterator = new $c_sci_NewVectorIterator($m_sci_Vector0$(), 0, 0);
}
$c_sci_Vector$.prototype = new $h_O();
$c_sci_Vector$.prototype.constructor = $c_sci_Vector$;
/** @constructor */
function $h_sci_Vector$() {
}
$h_sci_Vector$.prototype = $c_sci_Vector$.prototype;
var $d_sci_Vector$ = new $TypeData().initClass($c_sci_Vector$, "scala.collection.immutable.Vector$", ({
  sci_Vector$: 1,
  Ljava_io_Serializable: 1,
  sc_IterableFactory: 1,
  sc_SeqFactory: 1,
  sc_StrictOptimizedSeqFactory: 1
}));
var $n_sci_Vector$;
function $m_sci_Vector$() {
  if ((!$n_sci_Vector$)) {
    $n_sci_Vector$ = new $c_sci_Vector$();
  }
  return $n_sci_Vector$;
}
/** @constructor */
function $c_sr_ScalaRunTime$$anon$1(x$1) {
  this.sr_ScalaRunTime$$anon$1__f_x$2 = null;
  this.sr_ScalaRunTime$$anon$1__f_c = 0;
  this.sr_ScalaRunTime$$anon$1__f_cmax = 0;
  this.sr_ScalaRunTime$$anon$1__f_x$2 = x$1;
  $ct_sc_AbstractIterator__(this);
  this.sr_ScalaRunTime$$anon$1__f_c = 0;
  this.sr_ScalaRunTime$$anon$1__f_cmax = $n(x$1).productArity__I();
}
$c_sr_ScalaRunTime$$anon$1.prototype = new $h_sc_AbstractIterator();
$c_sr_ScalaRunTime$$anon$1.prototype.constructor = $c_sr_ScalaRunTime$$anon$1;
/** @constructor */
function $h_sr_ScalaRunTime$$anon$1() {
}
$h_sr_ScalaRunTime$$anon$1.prototype = $c_sr_ScalaRunTime$$anon$1.prototype;
$c_sr_ScalaRunTime$$anon$1.prototype.hasNext__Z = (function() {
  return (this.sr_ScalaRunTime$$anon$1__f_c < this.sr_ScalaRunTime$$anon$1__f_cmax);
});
$c_sr_ScalaRunTime$$anon$1.prototype.next__O = (function() {
  var result = $n(this.sr_ScalaRunTime$$anon$1__f_x$2).productElement__I__O(this.sr_ScalaRunTime$$anon$1__f_c);
  this.sr_ScalaRunTime$$anon$1__f_c = ((this.sr_ScalaRunTime$$anon$1__f_c + 1) | 0);
  return result;
});
var $d_sr_ScalaRunTime$$anon$1 = new $TypeData().initClass($c_sr_ScalaRunTime$$anon$1, "scala.runtime.ScalaRunTime$$anon$1", ({
  sr_ScalaRunTime$$anon$1: 1,
  sc_AbstractIterator: 1,
  sc_IterableOnce: 1,
  sc_IterableOnceOps: 1,
  sc_Iterator: 1
}));
class $c_jl_ArrayIndexOutOfBoundsException extends $c_jl_IndexOutOfBoundsException {
  constructor(s) {
    super();
    $ct_jl_IndexOutOfBoundsException__T__(this, s);
  }
}
var $d_jl_ArrayIndexOutOfBoundsException = new $TypeData().initClass($c_jl_ArrayIndexOutOfBoundsException, "java.lang.ArrayIndexOutOfBoundsException", ({
  jl_ArrayIndexOutOfBoundsException: 1,
  jl_IndexOutOfBoundsException: 1,
  jl_RuntimeException: 1,
  jl_Exception: 1,
  jl_Throwable: 1,
  Ljava_io_Serializable: 1
}));
function $f_jl_Double__doubleValue__D($thiz) {
  return $uD($thiz);
}
function $f_jl_Double__hashCode__I($thiz) {
  return $n($m_jl_Double$()).hashCode__D__I($f_jl_Double__doubleValue__D($thiz));
}
function $f_jl_Double__toString__T($thiz) {
  return $n($m_jl_Double$()).toString__D__T($f_jl_Double__doubleValue__D($thiz));
}
function $as_jl_Double(obj) {
  return ((((typeof obj) === "number") || (obj === null)) ? obj : $throwClassCastException(obj, "java.lang.Double"));
}
function $isArrayOf_jl_Double(obj, depth) {
  return (!(!(((obj && obj.$classData) && (obj.$classData.arrayDepth === depth)) && obj.$classData.arrayBase.ancestors.jl_Double)));
}
function $asArrayOf_jl_Double(obj, depth) {
  return (($isArrayOf_jl_Double(obj, depth) || (obj === null)) ? obj : $throwArrayCastException(obj, "Ljava.lang.Double;", depth));
}
var $d_jl_Double = new $TypeData().initClass(0, "java.lang.Double", ({
  jl_Double: 1,
  jl_Number: 1,
  Ljava_io_Serializable: 1,
  jl_Comparable: 1,
  jl_constant_Constable: 1,
  jl_constant_ConstantDesc: 1
}), ((x) => ((typeof x) === "number")));
function $f_jl_Float__floatValue__F($thiz) {
  return $uF($thiz);
}
function $f_jl_Float__hashCode__I($thiz) {
  return $n($m_jl_Float$()).hashCode__F__I($f_jl_Float__floatValue__F($thiz));
}
function $f_jl_Float__toString__T($thiz) {
  return $n($m_jl_Float$()).toString__F__T($f_jl_Float__floatValue__F($thiz));
}
var $d_jl_Float = new $TypeData().initClass(0, "java.lang.Float", ({
  jl_Float: 1,
  jl_Number: 1,
  Ljava_io_Serializable: 1,
  jl_Comparable: 1,
  jl_constant_Constable: 1,
  jl_constant_ConstantDesc: 1
}), ((x) => $isFloat(x)));
function $f_jl_Integer__intValue__I($thiz) {
  return $uI($thiz);
}
function $f_jl_Integer__hashCode__I($thiz) {
  return $f_jl_Integer__intValue__I($thiz);
}
function $f_jl_Integer__toString__T($thiz) {
  return $n($m_jl_Integer$()).toString__I__T($f_jl_Integer__intValue__I($thiz));
}
function $s_jl_Integer__numberOfLeadingZeros__I__I(i) {
  return $n($m_jl_Integer$()).numberOfLeadingZeros__I__I(i);
}
function $s_jl_Integer__rotateLeft__I__I__I(i, distance) {
  return $n($m_jl_Integer$()).rotateLeft__I__I__I(i, distance);
}
function $s_jl_Integer__remainderUnsigned__I__I__I(dividend, divisor) {
  return $n($m_jl_Integer$()).remainderUnsigned__I__I__I(dividend, divisor);
}
function $s_jl_Integer__divideUnsigned__I__I__I(dividend, divisor) {
  return $n($m_jl_Integer$()).divideUnsigned__I__I__I(dividend, divisor);
}
function $s_jl_Integer__compare__I__I__I(x, y) {
  return $n($m_jl_Integer$()).compare__I__I__I(x, y);
}
function $s_jl_Integer__parseInt__T__I(s) {
  return $n($m_jl_Integer$()).parseInt__T__I(s);
}
var $d_jl_Integer = new $TypeData().initClass(0, "java.lang.Integer", ({
  jl_Integer: 1,
  jl_Number: 1,
  Ljava_io_Serializable: 1,
  jl_Comparable: 1,
  jl_constant_Constable: 1,
  jl_constant_ConstantDesc: 1
}), ((x) => $isInt(x)));
function $f_jl_Long__longValue__J($thiz, $thizhi) {
  return $uJ($bL($thiz, $thizhi));
}
function $f_jl_Long__hashCode__I($thiz, $thizhi) {
  var $x_2 = $n($m_jl_Long$());
  var $x_1 = $f_jl_Long__longValue__J($thiz, $thizhi);
  return $x_2.hashCode__J__I($x_1.l, $x_1.h);
}
function $f_jl_Long__toString__T($thiz, $thizhi) {
  var $x_2 = $n($m_jl_Long$());
  var $x_1 = $f_jl_Long__longValue__J($thiz, $thizhi);
  return $x_2.toString__J__T($x_1.l, $x_1.h);
}
function $as_jl_Long(obj) {
  return (((obj instanceof $Long) || (obj === null)) ? obj : $throwClassCastException(obj, "java.lang.Long"));
}
function $isArrayOf_jl_Long(obj, depth) {
  return (!(!(((obj && obj.$classData) && (obj.$classData.arrayDepth === depth)) && obj.$classData.arrayBase.ancestors.jl_Long)));
}
function $asArrayOf_jl_Long(obj, depth) {
  return (($isArrayOf_jl_Long(obj, depth) || (obj === null)) ? obj : $throwArrayCastException(obj, "Ljava.lang.Long;", depth));
}
var $d_jl_Long = new $TypeData().initClass(0, "java.lang.Long", ({
  jl_Long: 1,
  jl_Number: 1,
  Ljava_io_Serializable: 1,
  jl_Comparable: 1,
  jl_constant_Constable: 1,
  jl_constant_ConstantDesc: 1
}), ((x) => (x instanceof $Long)));
class $c_jl_NumberFormatException extends $c_jl_IllegalArgumentException {
  constructor(s) {
    super();
    $ct_jl_IllegalArgumentException__T__(this, s);
  }
}
var $d_jl_NumberFormatException = new $TypeData().initClass($c_jl_NumberFormatException, "java.lang.NumberFormatException", ({
  jl_NumberFormatException: 1,
  jl_IllegalArgumentException: 1,
  jl_RuntimeException: 1,
  jl_Exception: 1,
  jl_Throwable: 1,
  Ljava_io_Serializable: 1
}));
function $f_T__java$lang$_String$$thisString__T($thiz) {
  return $as_T($thiz);
}
function $f_T__length__I($thiz) {
  return $thiz.length;
}
function $f_T__charAt__I__C($thiz, index) {
  return $charAt($thiz, index);
}
function $f_T__hashCode__I($thiz) {
  var n = $f_T__length__I($thiz);
  var h = 0;
  var i = 0;
  while ((i !== n)) {
    h = (((((h << 5) - h) | 0) + $f_T__charAt__I__C($thiz, i)) | 0);
    i = ((i + 1) | 0);
  }
  return h;
}
function $f_T__contains__jl_CharSequence__Z($thiz, s) {
  return ($f_T__indexOf__T__I($thiz, $dp_toString__T($n(s))) !== (-1));
}
function $f_T__indexOf__T__I($thiz, str) {
  return $uI($f_T__java$lang$_String$$thisString__T($thiz).indexOf(str));
}
function $f_T__toString__T($thiz) {
  return $f_T__java$lang$_String$$thisString__T($thiz);
}
function $s_T__valueOf__O__T(obj) {
  return $n($m_jl_String$()).valueOf__O__T(obj);
}
function $s_T__valueOf__I__T(i) {
  return $n($m_jl_String$()).valueOf__I__T(i);
}
function $as_T(obj) {
  return ((((typeof obj) === "string") || (obj === null)) ? obj : $throwClassCastException(obj, "java.lang.String"));
}
function $isArrayOf_T(obj, depth) {
  return (!(!(((obj && obj.$classData) && (obj.$classData.arrayDepth === depth)) && obj.$classData.arrayBase.ancestors.T)));
}
function $asArrayOf_T(obj, depth) {
  return (($isArrayOf_T(obj, depth) || (obj === null)) ? obj : $throwArrayCastException(obj, "Ljava.lang.String;", depth));
}
var $d_T = new $TypeData().initClass(0, "java.lang.String", ({
  T: 1,
  Ljava_io_Serializable: 1,
  jl_Comparable: 1,
  jl_CharSequence: 1,
  jl_constant_Constable: 1,
  jl_constant_ConstantDesc: 1
}), ((x) => ((typeof x) === "string")));
function $ct_jl_StringIndexOutOfBoundsException__T__($thiz, s) {
  $ct_jl_IndexOutOfBoundsException__T__($thiz, s);
  return $thiz;
}
function $ct_jl_StringIndexOutOfBoundsException__I__($thiz, index) {
  $ct_jl_StringIndexOutOfBoundsException__T__($thiz, ("String index out of range: " + index));
  return $thiz;
}
class $c_jl_StringIndexOutOfBoundsException extends $c_jl_IndexOutOfBoundsException {
}
var $d_jl_StringIndexOutOfBoundsException = new $TypeData().initClass($c_jl_StringIndexOutOfBoundsException, "java.lang.StringIndexOutOfBoundsException", ({
  jl_StringIndexOutOfBoundsException: 1,
  jl_IndexOutOfBoundsException: 1,
  jl_RuntimeException: 1,
  jl_Exception: 1,
  jl_Throwable: 1,
  Ljava_io_Serializable: 1
}));
/** @constructor */
function $c_s_None$() {
  $ct_s_Option__(this);
  $n_s_None$ = this;
}
$c_s_None$.prototype = new $h_s_Option();
$c_s_None$.prototype.constructor = $c_s_None$;
/** @constructor */
function $h_s_None$() {
}
$h_s_None$.prototype = $c_s_None$.prototype;
$c_s_None$.prototype.hashCode__I = (function() {
  return 2433880;
});
$c_s_None$.prototype.toString__T = (function() {
  return "None";
});
$c_s_None$.prototype.productArity__I = (function() {
  return 0;
});
$c_s_None$.prototype.productPrefix__T = (function() {
  return "None";
});
$c_s_None$.prototype.productElement__I__O = (function(n) {
  var x5 = n;
  throw $ct_jl_IndexOutOfBoundsException__I__(new $c_jl_IndexOutOfBoundsException(), n);
});
$c_s_None$.prototype.get__E = (function() {
  throw new $c_ju_NoSuchElementException("None.get");
});
$c_s_None$.prototype.get__O = (function() {
  this.get__E();
});
var $d_s_None$ = new $TypeData().initClass($c_s_None$, "scala.None$", ({
  s_None$: 1,
  s_Option: 1,
  sc_IterableOnce: 1,
  s_Equals: 1,
  s_Product: 1,
  Ljava_io_Serializable: 1
}));
var $n_s_None$;
function $m_s_None$() {
  if ((!$n_s_None$)) {
    $n_s_None$ = new $c_s_None$();
  }
  return $n_s_None$;
}
/** @constructor */
function $c_s_Some(value) {
  this.s_Some__f_value = null;
  this.s_Some__f_value = value;
  $ct_s_Option__(this);
}
$c_s_Some.prototype = new $h_s_Option();
$c_s_Some.prototype.constructor = $c_s_Some;
/** @constructor */
function $h_s_Some() {
}
$h_s_Some.prototype = $c_s_Some.prototype;
$c_s_Some.prototype.hashCode__I = (function() {
  return $n($m_s_util_hashing_MurmurHash3$()).productHash__s_Product__I__Z__I(this, 1323286827, true);
});
$c_s_Some.prototype.toString__T = (function() {
  return $n($m_sr_ScalaRunTime$())._toString__s_Product__T(this);
});
$c_s_Some.prototype.productArity__I = (function() {
  return 1;
});
$c_s_Some.prototype.productPrefix__T = (function() {
  return "Some";
});
$c_s_Some.prototype.productElement__I__O = (function(n) {
  var x3 = n;
  if ((0 === x3)) {
    return this.value__O();
  }
  throw $ct_jl_IndexOutOfBoundsException__I__(new $c_jl_IndexOutOfBoundsException(), n);
});
$c_s_Some.prototype.value__O = (function() {
  return this.s_Some__f_value;
});
$c_s_Some.prototype.get__O = (function() {
  return this.value__O();
});
var $d_s_Some = new $TypeData().initClass($c_s_Some, "scala.Some", ({
  s_Some: 1,
  s_Option: 1,
  sc_IterableOnce: 1,
  s_Equals: 1,
  s_Product: 1,
  Ljava_io_Serializable: 1
}));
function $ct_sc_AbstractIterable__($thiz) {
  $ct_O__($thiz);
  $f_sc_IterableOnce__$init$__V($thiz);
  $f_sc_IterableOnceOps__$init$__V($thiz);
  $f_sc_IterableOps__$init$__V($thiz);
  $f_sc_IterableFactoryDefaults__$init$__V($thiz);
  $f_sc_Iterable__$init$__V($thiz);
  return $thiz;
}
/** @constructor */
function $c_sc_AbstractIterable() {
}
$c_sc_AbstractIterable.prototype = new $h_O();
$c_sc_AbstractIterable.prototype.constructor = $c_sc_AbstractIterable;
/** @constructor */
function $h_sc_AbstractIterable() {
}
$h_sc_AbstractIterable.prototype = $c_sc_AbstractIterable.prototype;
$c_sc_AbstractIterable.prototype.exists__F1__Z = (function(p) {
  return $f_sc_IterableOnceOps__exists__F1__Z(this, p);
});
$c_sc_AbstractIterable.prototype.find__F1__s_Option = (function(p) {
  return $f_sc_IterableOnceOps__find__F1__s_Option(this, p);
});
$c_sc_AbstractIterable.prototype.nonEmpty__Z = (function() {
  return $f_sc_IterableOnceOps__nonEmpty__Z(this);
});
$c_sc_AbstractIterable.prototype.mkString__T__T__T__T = (function(start, sep, end) {
  return $f_sc_IterableOnceOps__mkString__T__T__T__T(this, start, sep, end);
});
$c_sc_AbstractIterable.prototype.addString__scm_StringBuilder__T__T__T__scm_StringBuilder = (function(b, start, sep, end) {
  return $f_sc_IterableOnceOps__addString__scm_StringBuilder__T__T__T__scm_StringBuilder(this, b, start, sep, end);
});
$c_sc_AbstractIterable.prototype.coll__sc_Iterable = (function() {
  return $f_sc_Iterable__coll__sc_Iterable(this);
});
$c_sc_AbstractIterable.prototype.className__T = (function() {
  return $f_sc_Iterable__className__T(this);
});
$c_sc_AbstractIterable.prototype.coll__O = (function() {
  return this.coll__sc_Iterable();
});
function $p_sc_IndexedSeqView$IndexedSeqViewIterator___hasNext__Z($thiz) {
  return ($thiz.sc_IndexedSeqView$IndexedSeqViewIterator__f_remainder > 0);
}
/** @constructor */
function $c_sc_IndexedSeqView$IndexedSeqViewIterator(self) {
  this.sc_IndexedSeqView$IndexedSeqViewIterator__f_self = null;
  this.sc_IndexedSeqView$IndexedSeqViewIterator__f_current = 0;
  this.sc_IndexedSeqView$IndexedSeqViewIterator__f_remainder = 0;
  this.sc_IndexedSeqView$IndexedSeqViewIterator__f_self = self;
  $ct_sc_AbstractIterator__(this);
  this.sc_IndexedSeqView$IndexedSeqViewIterator__f_current = 0;
  this.sc_IndexedSeqView$IndexedSeqViewIterator__f_remainder = $n(self).length__I();
}
$c_sc_IndexedSeqView$IndexedSeqViewIterator.prototype = new $h_sc_AbstractIterator();
$c_sc_IndexedSeqView$IndexedSeqViewIterator.prototype.constructor = $c_sc_IndexedSeqView$IndexedSeqViewIterator;
/** @constructor */
function $h_sc_IndexedSeqView$IndexedSeqViewIterator() {
}
$h_sc_IndexedSeqView$IndexedSeqViewIterator.prototype = $c_sc_IndexedSeqView$IndexedSeqViewIterator.prototype;
$c_sc_IndexedSeqView$IndexedSeqViewIterator.prototype.knownSize__I = (function() {
  return this.sc_IndexedSeqView$IndexedSeqViewIterator__f_remainder;
});
$c_sc_IndexedSeqView$IndexedSeqViewIterator.prototype.hasNext__Z = (function() {
  return $p_sc_IndexedSeqView$IndexedSeqViewIterator___hasNext__Z(this);
});
$c_sc_IndexedSeqView$IndexedSeqViewIterator.prototype.next__O = (function() {
  if ($p_sc_IndexedSeqView$IndexedSeqViewIterator___hasNext__Z(this)) {
    var r = $n(this.sc_IndexedSeqView$IndexedSeqViewIterator__f_self).apply__I__O(this.sc_IndexedSeqView$IndexedSeqViewIterator__f_current);
    this.sc_IndexedSeqView$IndexedSeqViewIterator__f_current = ((this.sc_IndexedSeqView$IndexedSeqViewIterator__f_current + 1) | 0);
    this.sc_IndexedSeqView$IndexedSeqViewIterator__f_remainder = ((this.sc_IndexedSeqView$IndexedSeqViewIterator__f_remainder - 1) | 0);
    return r;
  } else {
    return $n($n($m_sc_Iterator$()).empty__sc_Iterator()).next__O();
  }
});
var $d_sc_IndexedSeqView$IndexedSeqViewIterator = new $TypeData().initClass($c_sc_IndexedSeqView$IndexedSeqViewIterator, "scala.collection.IndexedSeqView$IndexedSeqViewIterator", ({
  sc_IndexedSeqView$IndexedSeqViewIterator: 1,
  sc_AbstractIterator: 1,
  sc_IterableOnce: 1,
  sc_IterableOnceOps: 1,
  sc_Iterator: 1,
  Ljava_io_Serializable: 1
}));
function $f_sc_StrictOptimizedSeqOps__$init$__V($thiz) {
}
function $f_sci_Iterable__$init$__V($thiz) {
}
function $p_sci_NewVectorIterator__totalLength__I($thiz) {
  return $thiz.sci_NewVectorIterator__f_totalLength;
}
function $p_sci_NewVectorIterator__sliceCount__I($thiz) {
  return $thiz.sci_NewVectorIterator__f_sliceCount;
}
function $p_sci_NewVectorIterator__advanceSlice__V($thiz) {
  if ((!$thiz.hasNext__Z())) {
    $n($n($m_sc_Iterator$()).empty__sc_Iterator()).next__O();
  }
  $thiz.sci_NewVectorIterator__f_sliceIdx = (($thiz.sci_NewVectorIterator__f_sliceIdx + 1) | 0);
  var slice = $n($thiz.sci_NewVectorIterator__f_v).vectorSlice__I__AO($thiz.sci_NewVectorIterator__f_sliceIdx);
  while (($n(slice).u.length === 0)) {
    $thiz.sci_NewVectorIterator__f_sliceIdx = (($thiz.sci_NewVectorIterator__f_sliceIdx + 1) | 0);
    slice = $n($thiz.sci_NewVectorIterator__f_v).vectorSlice__I__AO($thiz.sci_NewVectorIterator__f_sliceIdx);
  }
  $thiz.sci_NewVectorIterator__f_sliceStart = $thiz.sci_NewVectorIterator__f_sliceEnd;
  $thiz.sci_NewVectorIterator__f_sliceDim = $n($m_sci_VectorInline$()).vectorSliceDim__I__I__I($p_sci_NewVectorIterator__sliceCount__I($thiz), $thiz.sci_NewVectorIterator__f_sliceIdx);
  var x46 = $thiz.sci_NewVectorIterator__f_sliceDim;
  switch (x46) {
    case 1: {
      $thiz.sci_NewVectorIterator__f_a1 = slice;
      break;
    }
    case 2: {
      $thiz.sci_NewVectorIterator__f_a2 = $asArrayOf_O(slice, 2);
      break;
    }
    case 3: {
      $thiz.sci_NewVectorIterator__f_a3 = $asArrayOf_O(slice, 3);
      break;
    }
    case 4: {
      $thiz.sci_NewVectorIterator__f_a4 = $asArrayOf_O(slice, 4);
      break;
    }
    case 5: {
      $thiz.sci_NewVectorIterator__f_a5 = $asArrayOf_O(slice, 5);
      break;
    }
    case 6: {
      $thiz.sci_NewVectorIterator__f_a6 = $asArrayOf_O(slice, 6);
      break;
    }
    default: {
      throw new $c_s_MatchError(x46);
    }
  }
  $thiz.sci_NewVectorIterator__f_sliceEnd = (($thiz.sci_NewVectorIterator__f_sliceStart + Math.imul($n(slice).u.length, (1 << Math.imul(5, (($thiz.sci_NewVectorIterator__f_sliceDim - 1) | 0))))) | 0);
  if (($thiz.sci_NewVectorIterator__f_sliceEnd > $p_sci_NewVectorIterator__totalLength__I($thiz))) {
    $thiz.sci_NewVectorIterator__f_sliceEnd = $p_sci_NewVectorIterator__totalLength__I($thiz);
  }
  if (($thiz.sci_NewVectorIterator__f_sliceDim > 1)) {
    $thiz.sci_NewVectorIterator__f_oldPos = (((1 << Math.imul(5, $thiz.sci_NewVectorIterator__f_sliceDim)) - 1) | 0);
  }
}
function $p_sci_NewVectorIterator__advance__V($thiz) {
  var pos = (((($thiz.sci_NewVectorIterator__f_i1 - $thiz.sci_NewVectorIterator__f_len1) | 0) + $p_sci_NewVectorIterator__totalLength__I($thiz)) | 0);
  if ((pos === $thiz.sci_NewVectorIterator__f_sliceEnd)) {
    $p_sci_NewVectorIterator__advanceSlice__V($thiz);
  }
  if (($thiz.sci_NewVectorIterator__f_sliceDim > 1)) {
    var io = ((pos - $thiz.sci_NewVectorIterator__f_sliceStart) | 0);
    var xor = ($thiz.sci_NewVectorIterator__f_oldPos ^ io);
    $p_sci_NewVectorIterator__advanceA__I__I__V($thiz, io, xor);
    $thiz.sci_NewVectorIterator__f_oldPos = io;
  }
  $thiz.sci_NewVectorIterator__f_len1 = (($thiz.sci_NewVectorIterator__f_len1 - $thiz.sci_NewVectorIterator__f_i1) | 0);
  $thiz.sci_NewVectorIterator__f_a1len = $s_jl_Math__min__I__I__I($n($thiz.sci_NewVectorIterator__f_a1).u.length, $thiz.sci_NewVectorIterator__f_len1);
  $thiz.sci_NewVectorIterator__f_i1 = 0;
}
function $p_sci_NewVectorIterator__advanceA__I__I__V($thiz, io, xor) {
  if ((xor < 1024)) {
    $thiz.sci_NewVectorIterator__f_a1 = $n($thiz.sci_NewVectorIterator__f_a2).get((((io >>> 5) | 0) & 31));
  } else if ((xor < 32768)) {
    $thiz.sci_NewVectorIterator__f_a2 = $n($thiz.sci_NewVectorIterator__f_a3).get((((io >>> 10) | 0) & 31));
    $thiz.sci_NewVectorIterator__f_a1 = $n($thiz.sci_NewVectorIterator__f_a2).get(0);
  } else if ((xor < 1048576)) {
    $thiz.sci_NewVectorIterator__f_a3 = $n($thiz.sci_NewVectorIterator__f_a4).get((((io >>> 15) | 0) & 31));
    $thiz.sci_NewVectorIterator__f_a2 = $n($thiz.sci_NewVectorIterator__f_a3).get(0);
    $thiz.sci_NewVectorIterator__f_a1 = $n($thiz.sci_NewVectorIterator__f_a2).get(0);
  } else if ((xor < 33554432)) {
    $thiz.sci_NewVectorIterator__f_a4 = $n($thiz.sci_NewVectorIterator__f_a5).get((((io >>> 20) | 0) & 31));
    $thiz.sci_NewVectorIterator__f_a3 = $n($thiz.sci_NewVectorIterator__f_a4).get(0);
    $thiz.sci_NewVectorIterator__f_a2 = $n($thiz.sci_NewVectorIterator__f_a3).get(0);
    $thiz.sci_NewVectorIterator__f_a1 = $n($thiz.sci_NewVectorIterator__f_a2).get(0);
  } else {
    $thiz.sci_NewVectorIterator__f_a5 = $n($thiz.sci_NewVectorIterator__f_a6).get(((io >>> 25) | 0));
    $thiz.sci_NewVectorIterator__f_a4 = $n($thiz.sci_NewVectorIterator__f_a5).get(0);
    $thiz.sci_NewVectorIterator__f_a3 = $n($thiz.sci_NewVectorIterator__f_a4).get(0);
    $thiz.sci_NewVectorIterator__f_a2 = $n($thiz.sci_NewVectorIterator__f_a3).get(0);
    $thiz.sci_NewVectorIterator__f_a1 = $n($thiz.sci_NewVectorIterator__f_a2).get(0);
  }
}
/** @constructor */
function $c_sci_NewVectorIterator(v, totalLength, sliceCount) {
  this.sci_NewVectorIterator__f_v = null;
  this.sci_NewVectorIterator__f_totalLength = 0;
  this.sci_NewVectorIterator__f_sliceCount = 0;
  this.sci_NewVectorIterator__f_a1 = null;
  this.sci_NewVectorIterator__f_a2 = null;
  this.sci_NewVectorIterator__f_a3 = null;
  this.sci_NewVectorIterator__f_a4 = null;
  this.sci_NewVectorIterator__f_a5 = null;
  this.sci_NewVectorIterator__f_a6 = null;
  this.sci_NewVectorIterator__f_a1len = 0;
  this.sci_NewVectorIterator__f_i1 = 0;
  this.sci_NewVectorIterator__f_oldPos = 0;
  this.sci_NewVectorIterator__f_len1 = 0;
  this.sci_NewVectorIterator__f_sliceIdx = 0;
  this.sci_NewVectorIterator__f_sliceDim = 0;
  this.sci_NewVectorIterator__f_sliceStart = 0;
  this.sci_NewVectorIterator__f_sliceEnd = 0;
  this.sci_NewVectorIterator__f_v = v;
  this.sci_NewVectorIterator__f_totalLength = totalLength;
  this.sci_NewVectorIterator__f_sliceCount = sliceCount;
  $ct_sc_AbstractIterator__(this);
  this.sci_NewVectorIterator__f_a1 = $n(v).prefix1__AO();
  this.sci_NewVectorIterator__f_a1len = $n(this.sci_NewVectorIterator__f_a1).u.length;
  this.sci_NewVectorIterator__f_i1 = 0;
  this.sci_NewVectorIterator__f_oldPos = 0;
  this.sci_NewVectorIterator__f_len1 = $p_sci_NewVectorIterator__totalLength__I(this);
  this.sci_NewVectorIterator__f_sliceIdx = 0;
  this.sci_NewVectorIterator__f_sliceDim = 1;
  this.sci_NewVectorIterator__f_sliceStart = 0;
  this.sci_NewVectorIterator__f_sliceEnd = this.sci_NewVectorIterator__f_a1len;
}
$c_sci_NewVectorIterator.prototype = new $h_sc_AbstractIterator();
$c_sci_NewVectorIterator.prototype.constructor = $c_sci_NewVectorIterator;
/** @constructor */
function $h_sci_NewVectorIterator() {
}
$h_sci_NewVectorIterator.prototype = $c_sci_NewVectorIterator.prototype;
$c_sci_NewVectorIterator.prototype.knownSize__I = (function() {
  return ((this.sci_NewVectorIterator__f_len1 - this.sci_NewVectorIterator__f_i1) | 0);
});
$c_sci_NewVectorIterator.prototype.hasNext__Z = (function() {
  return (this.sci_NewVectorIterator__f_len1 > this.sci_NewVectorIterator__f_i1);
});
$c_sci_NewVectorIterator.prototype.next__O = (function() {
  if ((this.sci_NewVectorIterator__f_i1 === this.sci_NewVectorIterator__f_a1len)) {
    $p_sci_NewVectorIterator__advance__V(this);
  }
  var r = $n(this.sci_NewVectorIterator__f_a1).get(this.sci_NewVectorIterator__f_i1);
  this.sci_NewVectorIterator__f_i1 = ((this.sci_NewVectorIterator__f_i1 + 1) | 0);
  return r;
});
var $d_sci_NewVectorIterator = new $TypeData().initClass($c_sci_NewVectorIterator, "scala.collection.immutable.NewVectorIterator", ({
  sci_NewVectorIterator: 1,
  sc_AbstractIterator: 1,
  sc_IterableOnce: 1,
  sc_IterableOnceOps: 1,
  sc_Iterator: 1,
  jl_Cloneable: 1
}));
/** @constructor */
function $c_sci_RangeIterator(start, step, lastElement, initiallyEmpty) {
  this.sci_RangeIterator__f_step = 0;
  this.sci_RangeIterator__f_lastElement = 0;
  this.sci_RangeIterator__f__hasNext = false;
  this.sci_RangeIterator__f__next = 0;
  this.sci_RangeIterator__f_step = step;
  this.sci_RangeIterator__f_lastElement = lastElement;
  $ct_sc_AbstractIterator__(this);
  this.sci_RangeIterator__f__hasNext = (!initiallyEmpty);
  this.sci_RangeIterator__f__next = start;
}
$c_sci_RangeIterator.prototype = new $h_sc_AbstractIterator();
$c_sci_RangeIterator.prototype.constructor = $c_sci_RangeIterator;
/** @constructor */
function $h_sci_RangeIterator() {
}
$h_sci_RangeIterator.prototype = $c_sci_RangeIterator.prototype;
$c_sci_RangeIterator.prototype.knownSize__I = (function() {
  return (this.sci_RangeIterator__f__hasNext ? ((((((this.sci_RangeIterator__f_lastElement - this.sci_RangeIterator__f__next) | 0) / $checkIntDivisor(this.sci_RangeIterator__f_step)) | 0) + 1) | 0) : 0);
});
$c_sci_RangeIterator.prototype.hasNext__Z = (function() {
  return this.sci_RangeIterator__f__hasNext;
});
$c_sci_RangeIterator.prototype.next__I = (function() {
  if ((!this.sci_RangeIterator__f__hasNext)) {
    $n($n($m_sc_Iterator$()).empty__sc_Iterator()).next__O();
  }
  var value = this.sci_RangeIterator__f__next;
  this.sci_RangeIterator__f__hasNext = (value !== this.sci_RangeIterator__f_lastElement);
  this.sci_RangeIterator__f__next = ((value + this.sci_RangeIterator__f_step) | 0);
  return value;
});
$c_sci_RangeIterator.prototype.next__O = (function() {
  return this.next__I();
});
var $d_sci_RangeIterator = new $TypeData().initClass($c_sci_RangeIterator, "scala.collection.immutable.RangeIterator", ({
  sci_RangeIterator: 1,
  sc_AbstractIterator: 1,
  sc_IterableOnce: 1,
  sc_IterableOnceOps: 1,
  sc_Iterator: 1,
  Ljava_io_Serializable: 1
}));
function $f_scm_Iterable__$init$__V($thiz) {
}
function $f_sc_View__$init$__V($thiz) {
}
function $f_sc_View__toString__T($thiz) {
  return ($thiz.className__T() + "(<not computed>)");
}
function $f_sci_IndexedSeqOps__$init$__V($thiz) {
}
function $f_scm_SeqOps__$init$__V($thiz) {
}
class $c_sjs_js_JavaScriptException extends $c_jl_RuntimeException {
  constructor(exception) {
    super();
    this.sjs_js_JavaScriptException__f_exception = null;
    this.sjs_js_JavaScriptException__f_exception = exception;
    $ct_jl_RuntimeException__(this);
    $f_s_Product__$init$__V(this);
  }
  exception__O() {
    return this.sjs_js_JavaScriptException__f_exception;
  }
  getMessage__T() {
    return $dp_toString__T($n(this.exception__O()));
  }
  productPrefix__T() {
    return "JavaScriptException";
  }
  productArity__I() {
    return 1;
  }
  productElement__I__O(x$1) {
    var x1 = x$1;
    return ((x1 === 0) ? this.exception__O() : $s_sr_Statics__ioobe__I__O(x$1));
  }
  productIterator__sc_Iterator() {
    return $n($m_sr_ScalaRunTime$()).typedProductIterator__s_Product__sc_Iterator(this);
  }
  hashCode__I() {
    return $n($m_s_util_hashing_MurmurHash3$()).productHash__s_Product__I__Z__I(this, 1744042595, true);
  }
}
function $as_sjs_js_JavaScriptException(obj) {
  return (((obj instanceof $c_sjs_js_JavaScriptException) || (obj === null)) ? obj : $throwClassCastException(obj, "scala.scalajs.js.JavaScriptException"));
}
function $isArrayOf_sjs_js_JavaScriptException(obj, depth) {
  return (!(!(((obj && obj.$classData) && (obj.$classData.arrayDepth === depth)) && obj.$classData.arrayBase.ancestors.sjs_js_JavaScriptException)));
}
function $asArrayOf_sjs_js_JavaScriptException(obj, depth) {
  return (($isArrayOf_sjs_js_JavaScriptException(obj, depth) || (obj === null)) ? obj : $throwArrayCastException(obj, "Lscala.scalajs.js.JavaScriptException;", depth));
}
var $d_sjs_js_JavaScriptException = new $TypeData().initClass($c_sjs_js_JavaScriptException, "scala.scalajs.js.JavaScriptException", ({
  sjs_js_JavaScriptException: 1,
  jl_RuntimeException: 1,
  jl_Exception: 1,
  jl_Throwable: 1,
  Ljava_io_Serializable: 1,
  s_Product: 1,
  s_Equals: 1
}));
function $f_sc_StrictOptimizedLinearSeqOps__$init$__V($thiz) {
}
function $f_sc_StrictOptimizedLinearSeqOps__drop__I__sc_LinearSeq($thiz, n) {
  return $p_sc_StrictOptimizedLinearSeqOps__loop$2__I__sc_LinearSeq__sc_LinearSeq($thiz, n, $as_sc_LinearSeq($thiz.coll__O()));
}
function $p_sc_StrictOptimizedLinearSeqOps__loop$2__I__sc_LinearSeq__sc_LinearSeq($thiz, n, s) {
  var s$tailLocal1 = s;
  var n$tailLocal1 = n;
  while (true) {
    if (((n$tailLocal1 <= 0) || $n(s$tailLocal1).isEmpty__Z())) {
      return s$tailLocal1;
    } else {
      var n$tailLocal1$tmp1 = ((n$tailLocal1 - 1) | 0);
      var s$tailLocal1$tmp1 = $as_sc_LinearSeq($n(s$tailLocal1).tail__O());
      n$tailLocal1 = n$tailLocal1$tmp1;
      s$tailLocal1 = s$tailLocal1$tmp1;
    }
  }
}
function $f_sci_StrictOptimizedSeqOps__$init$__V($thiz) {
}
function $ct_sc_AbstractView__($thiz) {
  $ct_sc_AbstractIterable__($thiz);
  $f_sc_View__$init$__V($thiz);
  return $thiz;
}
/** @constructor */
function $c_sc_AbstractView() {
}
$c_sc_AbstractView.prototype = new $h_sc_AbstractIterable();
$c_sc_AbstractView.prototype.constructor = $c_sc_AbstractView;
/** @constructor */
function $h_sc_AbstractView() {
}
$h_sc_AbstractView.prototype = $c_sc_AbstractView.prototype;
$c_sc_AbstractView.prototype.toString__T = (function() {
  return $f_sc_View__toString__T(this);
});
function $f_sc_SeqView__$init$__V($thiz) {
}
function $f_scm_IndexedSeqOps__$init$__V($thiz) {
}
function $f_sc_Seq__$init$__V($thiz) {
}
function $f_sc_Seq__hashCode__I($thiz) {
  return $n($m_s_util_hashing_MurmurHash3$()).seqHash__sc_Seq__I($thiz);
}
function $f_sc_Seq__toString__T($thiz) {
  return $f_sc_Iterable__toString__T($thiz);
}
function $f_sc_IndexedSeqView__$init$__V($thiz) {
}
function $f_sc_IndexedSeqView__view__sc_IndexedSeqView($thiz) {
  return $thiz;
}
function $f_sc_IndexedSeqView__iterator__sc_Iterator($thiz) {
  return new $c_sc_IndexedSeqView$IndexedSeqViewIterator($thiz);
}
function $f_sc_IndexedSeqView__stringPrefix__T($thiz) {
  return "IndexedSeqView";
}
function $ct_sc_AbstractSeq__($thiz) {
  $ct_sc_AbstractIterable__($thiz);
  $f_s_PartialFunction__$init$__V($thiz);
  $f_sc_SeqOps__$init$__V($thiz);
  $f_sc_Seq__$init$__V($thiz);
  return $thiz;
}
/** @constructor */
function $c_sc_AbstractSeq() {
}
$c_sc_AbstractSeq.prototype = new $h_sc_AbstractIterable();
$c_sc_AbstractSeq.prototype.constructor = $c_sc_AbstractSeq;
/** @constructor */
function $h_sc_AbstractSeq() {
}
$h_sc_AbstractSeq.prototype = $c_sc_AbstractSeq.prototype;
$c_sc_AbstractSeq.prototype.isEmpty__Z = (function() {
  return $f_sc_SeqOps__isEmpty__Z(this);
});
$c_sc_AbstractSeq.prototype.hashCode__I = (function() {
  return $f_sc_Seq__hashCode__I(this);
});
$c_sc_AbstractSeq.prototype.toString__T = (function() {
  return $f_sc_Seq__toString__T(this);
});
function $ct_sc_AbstractSeqView__($thiz) {
  $ct_sc_AbstractView__($thiz);
  $f_sc_SeqOps__$init$__V($thiz);
  $f_sc_SeqView__$init$__V($thiz);
  return $thiz;
}
/** @constructor */
function $c_sc_AbstractSeqView() {
}
$c_sc_AbstractSeqView.prototype = new $h_sc_AbstractView();
$c_sc_AbstractSeqView.prototype.constructor = $c_sc_AbstractSeqView;
/** @constructor */
function $h_sc_AbstractSeqView() {
}
$h_sc_AbstractSeqView.prototype = $c_sc_AbstractSeqView.prototype;
function $f_sc_IndexedSeq__$init$__V($thiz) {
}
function $f_sc_IndexedSeq__stringPrefix__T($thiz) {
  return "IndexedSeq";
}
function $is_sc_IndexedSeq(obj) {
  return (!(!((obj && obj.$classData) && obj.$classData.ancestors.sc_IndexedSeq)));
}
function $as_sc_IndexedSeq(obj) {
  return (($is_sc_IndexedSeq(obj) || (obj === null)) ? obj : $throwClassCastException(obj, "scala.collection.IndexedSeq"));
}
function $isArrayOf_sc_IndexedSeq(obj, depth) {
  return (!(!(((obj && obj.$classData) && (obj.$classData.arrayDepth === depth)) && obj.$classData.arrayBase.ancestors.sc_IndexedSeq)));
}
function $asArrayOf_sc_IndexedSeq(obj, depth) {
  return (($isArrayOf_sc_IndexedSeq(obj, depth) || (obj === null)) ? obj : $throwArrayCastException(obj, "Lscala.collection.IndexedSeq;", depth));
}
function $f_sc_LinearSeq__$init$__V($thiz) {
}
function $f_sc_LinearSeq__stringPrefix__T($thiz) {
  return "LinearSeq";
}
function $is_sc_LinearSeq(obj) {
  return (!(!((obj && obj.$classData) && obj.$classData.ancestors.sc_LinearSeq)));
}
function $as_sc_LinearSeq(obj) {
  return (($is_sc_LinearSeq(obj) || (obj === null)) ? obj : $throwClassCastException(obj, "scala.collection.LinearSeq"));
}
function $isArrayOf_sc_LinearSeq(obj, depth) {
  return (!(!(((obj && obj.$classData) && (obj.$classData.arrayDepth === depth)) && obj.$classData.arrayBase.ancestors.sc_LinearSeq)));
}
function $asArrayOf_sc_LinearSeq(obj, depth) {
  return (($isArrayOf_sc_LinearSeq(obj, depth) || (obj === null)) ? obj : $throwArrayCastException(obj, "Lscala.collection.LinearSeq;", depth));
}
function $ct_sc_SeqView$Id__sc_SeqOps__($thiz, underlying) {
  $thiz.sc_SeqView$Id__f_underlying = underlying;
  $ct_sc_AbstractSeqView__($thiz);
  return $thiz;
}
/** @constructor */
function $c_sc_SeqView$Id() {
  this.sc_SeqView$Id__f_underlying = null;
}
$c_sc_SeqView$Id.prototype = new $h_sc_AbstractSeqView();
$c_sc_SeqView$Id.prototype.constructor = $c_sc_SeqView$Id;
/** @constructor */
function $h_sc_SeqView$Id() {
}
$h_sc_SeqView$Id.prototype = $c_sc_SeqView$Id.prototype;
$c_sc_SeqView$Id.prototype.apply__I__O = (function(idx) {
  return $n(this.sc_SeqView$Id__f_underlying).apply__I__O(idx);
});
$c_sc_SeqView$Id.prototype.length__I = (function() {
  return $n(this.sc_SeqView$Id__f_underlying).length__I();
});
$c_sc_SeqView$Id.prototype.isEmpty__Z = (function() {
  return $n(this.sc_SeqView$Id__f_underlying).isEmpty__Z();
});
function $f_sci_Seq__$init$__V($thiz) {
}
function $f_scm_Seq__$init$__V($thiz) {
}
/** @constructor */
function $c_sc_IndexedSeqView$Id(underlying) {
  this.sc_SeqView$Id__f_underlying = null;
  $ct_sc_SeqView$Id__sc_SeqOps__(this, underlying);
  $f_sc_IndexedSeqOps__$init$__V(this);
  $f_sc_IndexedSeqView__$init$__V(this);
}
$c_sc_IndexedSeqView$Id.prototype = new $h_sc_SeqView$Id();
$c_sc_IndexedSeqView$Id.prototype.constructor = $c_sc_IndexedSeqView$Id;
/** @constructor */
function $h_sc_IndexedSeqView$Id() {
}
$h_sc_IndexedSeqView$Id.prototype = $c_sc_IndexedSeqView$Id.prototype;
$c_sc_IndexedSeqView$Id.prototype.lengthCompare__I__I = (function(len) {
  return $f_sc_IndexedSeqOps__lengthCompare__I__I(this, len);
});
$c_sc_IndexedSeqView$Id.prototype.knownSize__I = (function() {
  return $f_sc_IndexedSeqOps__knownSize__I(this);
});
$c_sc_IndexedSeqView$Id.prototype.view__sc_IndexedSeqView = (function() {
  return $f_sc_IndexedSeqView__view__sc_IndexedSeqView(this);
});
$c_sc_IndexedSeqView$Id.prototype.iterator__sc_Iterator = (function() {
  return $f_sc_IndexedSeqView__iterator__sc_Iterator(this);
});
$c_sc_IndexedSeqView$Id.prototype.stringPrefix__T = (function() {
  return $f_sc_IndexedSeqView__stringPrefix__T(this);
});
var $d_sc_IndexedSeqView$Id = new $TypeData().initClass($c_sc_IndexedSeqView$Id, "scala.collection.IndexedSeqView$Id", ({
  sc_IndexedSeqView$Id: 1,
  sc_SeqView$Id: 1,
  sc_AbstractSeqView: 1,
  sc_AbstractView: 1,
  sc_AbstractIterable: 1,
  sc_IterableOnce: 1,
  sc_IterableOnceOps: 1,
  sc_IterableOps: 1,
  sc_IterableFactoryDefaults: 1,
  sc_Iterable: 1,
  Ljava_io_Serializable: 1,
  sc_View: 1,
  sc_SeqOps: 1,
  sc_SeqView: 1,
  sc_IndexedSeqOps: 1,
  sc_IndexedSeqView: 1
}));
function $ct_sci_AbstractSeq__($thiz) {
  $ct_sc_AbstractSeq__($thiz);
  $f_sci_Iterable__$init$__V($thiz);
  $f_sci_Seq__$init$__V($thiz);
  return $thiz;
}
/** @constructor */
function $c_sci_AbstractSeq() {
}
$c_sci_AbstractSeq.prototype = new $h_sc_AbstractSeq();
$c_sci_AbstractSeq.prototype.constructor = $c_sci_AbstractSeq;
/** @constructor */
function $h_sci_AbstractSeq() {
}
$h_sci_AbstractSeq.prototype = $c_sci_AbstractSeq.prototype;
function $f_sci_IndexedSeq__$init$__V($thiz) {
}
function $f_sci_LinearSeq__$init$__V($thiz) {
}
function $ct_sci_LazyListBase__O__($thiz, initialTail) {
  $ct_sci_AbstractSeq__($thiz);
  $thiz.sci_LazyListBase__f__tail = initialTail;
  return $thiz;
}
/** @constructor */
function $c_sci_LazyListBase() {
  this.sci_LazyListBase__f__tail = null;
}
$c_sci_LazyListBase.prototype = new $h_sci_AbstractSeq();
$c_sci_LazyListBase.prototype.constructor = $c_sci_LazyListBase;
/** @constructor */
function $h_sci_LazyListBase() {
}
$h_sci_LazyListBase.prototype = $c_sci_LazyListBase.prototype;
$c_sci_LazyListBase.prototype.scala$collection$immutable$LazyListBase$$_tail__O = (function() {
  return this.sci_LazyListBase__f__tail;
});
$c_sci_LazyListBase.prototype.scala$collection$immutable$LazyListBase$$_tail_$eq__O__V = (function(x$0) {
  this.sci_LazyListBase__f__tail = x$0;
});
$c_sci_LazyListBase.prototype.rawTail__O = (function() {
  return this.scala$collection$immutable$LazyListBase$$_tail__O();
});
$c_sci_LazyListBase.prototype.makeTailUpdater__sci_LazyListBase$TailUpdater = (function() {
  return new $c_sci_LazyListBase$TailUpdater();
});
function $ct_scm_AbstractSeq__($thiz) {
  $ct_sc_AbstractSeq__($thiz);
  $f_scm_Iterable__$init$__V($thiz);
  $f_scm_Cloneable__$init$__V($thiz);
  $f_scm_SeqOps__$init$__V($thiz);
  $f_scm_Seq__$init$__V($thiz);
  return $thiz;
}
/** @constructor */
function $c_scm_AbstractSeq() {
}
$c_scm_AbstractSeq.prototype = new $h_sc_AbstractSeq();
$c_scm_AbstractSeq.prototype.constructor = $c_scm_AbstractSeq;
/** @constructor */
function $h_scm_AbstractSeq() {
}
$h_scm_AbstractSeq.prototype = $c_scm_AbstractSeq.prototype;
function $f_scm_IndexedSeq__$init$__V($thiz) {
}
function $p_sci_LazyList__rawHead__O($thiz) {
  return $thiz.sci_LazyList__f__head;
}
function $p_sci_LazyList__isEvaluated__Z($thiz) {
  return ($thiz.sci_LazyList__f__head !== $m_sci_LazyList$Uninitialized$());
}
function $p_sci_LazyList__initState__V($thiz) {
  while ((!$p_sci_LazyList__isEvaluated__Z($thiz))) {
    var x3 = $thiz.rawTail__O();
    if ((x3 instanceof $c_jl_Thread)) {
      var x6 = $as_jl_Thread(x3);
      var t = x6;
      if ($n($m_sci_LazyListBase$()).isCurrentThread__jl_Thread__Z(t)) {
        $p_sci_LazyList__selfRef$1__E($thiz);
      }
      var ir = $n($m_sci_LazyListBase$()).InRace__jl_Thread__sci_LazyListBase$InRace(t);
      if ($n($n($m_sci_LazyList$()).scala$collection$immutable$LazyList$$$_tailUpdater__sci_LazyListBase$TailUpdater()).compareAndSet__sci_LazyListBase__O__O__Z($thiz, t, ir)) {
        $n(ir).await__V();
        continue;
      } else {
        continue;
      }
    }
    if (false) {
      var x5 = $as_sci_LazyListBase$InRace(x3);
      var ir$2 = x5;
      if ($n($m_sci_LazyListBase$()).isCurrentThread__jl_Thread__Z($n(ir$2).owner__jl_Thread())) {
        $p_sci_LazyList__selfRef$1__E($thiz);
      }
      $n(ir$2).await__V();
      continue;
    }
    if ($is_F0(x3)) {
      var x4 = $as_F0(x3);
      var fun = x4;
      if ($n($n($m_sci_LazyList$()).scala$collection$immutable$LazyList$$$_tailUpdater__sci_LazyListBase$TailUpdater()).compareAndSet__sci_LazyListBase__O__O__Z($thiz, fun, $s_jl_Thread__currentThread__jl_Thread())) {
        var ex = null;
        try {
          var l = $p_sci_LazyList__evaluated__sci_LazyList($n($as_sci_LazyList($n(fun).apply__O())));
        } catch (e) {
          var e$2 = ((e instanceof $c_jl_Throwable) ? e : new $c_sjs_js_JavaScriptException(e));
          if ((e$2 instanceof $c_jl_Exception)) {
            var e$3 = $as_jl_Exception(e$2);
            ex = e$3;
            var l = null;
          } else {
            var l;
            throw e;
          }
        }
        if ((ex === null)) {
          if ((l === null)) {
            $n($m_sr_Scala3RunTime$()).nnFail__E();
          }
          var newTail = $n(l).rawTail__O();
        } else {
          var newTail = fun;
        }
        var sentinel = $n($n($m_sci_LazyList$()).scala$collection$immutable$LazyList$$$_tailUpdater__sci_LazyListBase$TailUpdater()).getAndSet__sci_LazyListBase__O__O($thiz, newTail);
        if ((ex === null)) {
          if ((l === null)) {
            $n($m_sr_Scala3RunTime$()).nnFail__E();
          }
          $thiz.sci_LazyList__f__head = $p_sci_LazyList__rawHead__O($n(l));
        }
        matchResult1: {
          var x1 = sentinel;
          if (false) {
            var x2 = $as_sci_LazyListBase$InRace(x1);
            var ir$3 = x2;
            $n(ir$3).countDown__V();
            break matchResult1;
          }
        }
        if ((!(ex === null))) {
          var x$proxy1 = ex;
          if ((x$proxy1 === null)) {
            $n($m_sr_Scala3RunTime$()).nnFail__E();
          }
          var $x_1 = $n(x$proxy1);
          throw (($x_1 instanceof $c_sjs_js_JavaScriptException) ? $x_1.sjs_js_JavaScriptException__f_exception : $x_1);
        } else {
          continue;
        }
      } else {
        continue;
      }
    }
  }
}
function $p_sci_LazyList__evaluated__sci_LazyList($thiz) {
  while (true) {
    if ($p_sci_LazyList__isEvaluated__Z($thiz)) {
      return (($thiz.rawTail__O() === null) ? $n($m_sci_LazyList$()).sci_LazyList$__f_scala$collection$immutable$LazyList$$$Empty : $thiz);
    } else {
      $p_sci_LazyList__initState__V($thiz);
    }
  }
}
function $p_sci_LazyList__knownIsEmpty__Z($thiz) {
  return ($p_sci_LazyList__isEvaluated__Z($thiz) && $thiz.isEmpty__Z());
}
function $p_sci_LazyList__addStringNoForce__jl_StringBuilder__T__T__T__jl_StringBuilder($thiz, b, start, sep, end) {
  $n(b).append__T__jl_StringBuilder(start);
  if ((!$p_sci_LazyList__isEvaluated__Z($thiz))) {
    $n(b).append__T__jl_StringBuilder("<not computed>");
  } else if ((!$thiz.isEmpty__Z())) {
    $n(b).append__O__jl_StringBuilder($thiz.head__O());
    var cursor = $thiz;
    var scout = $thiz.tail__sci_LazyList();
    if ((cursor !== scout)) {
      cursor = scout;
      if ($n(scout).scala$collection$immutable$LazyList$$knownNonEmpty__Z()) {
        scout = $n(scout).tail__sci_LazyList();
        while (((cursor !== scout) && $n(scout).scala$collection$immutable$LazyList$$knownNonEmpty__Z())) {
          $p_sci_LazyList__appendHead$1__jl_StringBuilder__T__sci_LazyList__V($thiz, b, sep, cursor);
          cursor = $n(cursor).tail__sci_LazyList();
          scout = $n(scout).tail__sci_LazyList();
          if ($n(scout).scala$collection$immutable$LazyList$$knownNonEmpty__Z()) {
            scout = $n(scout).tail__sci_LazyList();
          }
        }
      }
    }
    if ((!$n(scout).scala$collection$immutable$LazyList$$knownNonEmpty__Z())) {
      while ((cursor !== scout)) {
        $p_sci_LazyList__appendHead$1__jl_StringBuilder__T__sci_LazyList__V($thiz, b, sep, cursor);
        cursor = $n(cursor).tail__sci_LazyList();
      }
      if ((!$p_sci_LazyList__isEvaluated__Z($n(cursor)))) {
        $n($n(b).append__T__jl_StringBuilder(sep)).append__T__jl_StringBuilder("<not computed>");
      }
    } else {
      if ((cursor !== $thiz)) {
        var runner = $thiz;
        while ((runner !== scout)) {
          runner = $n(runner).tail__sci_LazyList();
          scout = $n(scout).tail__sci_LazyList();
        }
        while (true) {
          var ct = $n(cursor).tail__sci_LazyList();
          if ((ct !== scout)) {
            $p_sci_LazyList__appendHead$1__jl_StringBuilder__T__sci_LazyList__V($thiz, b, sep, cursor);
          }
          cursor = ct;
          if ((cursor !== scout)) {
          } else {
            break;
          }
        }
      }
      $n($n(b).append__T__jl_StringBuilder(sep)).append__T__jl_StringBuilder("<cycle>");
    }
  }
  $n(b).append__T__jl_StringBuilder(end);
  return b;
}
function $p_sci_LazyList__selfRef$1__E($thiz) {
  throw $ct_jl_RuntimeException__T__(new $c_jl_RuntimeException(), "LazyList evaluation depends on its own result (self-reference); see docs for more info");
}
function $p_sci_LazyList__appendHead$1__jl_StringBuilder__T__sci_LazyList__V($thiz, b$1, sep$1, c) {
  $n($n(b$1).append__T__jl_StringBuilder(sep$1)).append__O__jl_StringBuilder($n(c).head__O());
}
/** @constructor */
function $c_sci_LazyList(lazyState) {
  this.sci_LazyListBase__f__tail = null;
  this.sci_LazyList__f__head = null;
  $ct_sci_LazyListBase__O__(this, ((lazyState === $m_sci_LazyList$EmptyMarker$()) ? null : lazyState));
  $f_sc_LinearSeqOps__$init$__V(this);
  $f_sc_LinearSeq__$init$__V(this);
  $f_sci_LinearSeq__$init$__V(this);
  this.sci_LazyList__f__head = ((lazyState === $m_sci_LazyList$EmptyMarker$()) ? null : $m_sci_LazyList$Uninitialized$());
}
$c_sci_LazyList.prototype = new $h_sci_LazyListBase();
$c_sci_LazyList.prototype.constructor = $c_sci_LazyList;
/** @constructor */
function $h_sci_LazyList() {
}
$h_sci_LazyList.prototype = $c_sci_LazyList.prototype;
$c_sci_LazyList.prototype.length__I = (function() {
  return $f_sc_LinearSeqOps__length__I(this);
});
$c_sci_LazyList.prototype.lengthCompare__I__I = (function(len) {
  return $f_sc_LinearSeqOps__lengthCompare__I__I(this, len);
});
$c_sci_LazyList.prototype.apply__I__O = (function(n) {
  return $f_sc_LinearSeqOps__apply__I__O(this, n);
});
$c_sci_LazyList.prototype.stringPrefix__T = (function() {
  return $f_sc_LinearSeq__stringPrefix__T(this);
});
$c_sci_LazyList.prototype.isEmpty__Z = (function() {
  return ($p_sci_LazyList__evaluated__sci_LazyList(this) === $n($m_sci_LazyList$()).sci_LazyList$__f_scala$collection$immutable$LazyList$$$Empty);
});
$c_sci_LazyList.prototype.knownSize__I = (function() {
  return ($p_sci_LazyList__knownIsEmpty__Z(this) ? 0 : (-1));
});
$c_sci_LazyList.prototype.head__O = (function() {
  if (($p_sci_LazyList__evaluated__sci_LazyList(this) === $n($m_sci_LazyList$()).sci_LazyList$__f_scala$collection$immutable$LazyList$$$Empty)) {
    throw new $c_ju_NoSuchElementException("head of empty lazy list");
  } else {
    return $p_sci_LazyList__rawHead__O(this);
  }
});
$c_sci_LazyList.prototype.tail__sci_LazyList = (function() {
  if (($p_sci_LazyList__evaluated__sci_LazyList(this) === $n($m_sci_LazyList$()).sci_LazyList$__f_scala$collection$immutable$LazyList$$$Empty)) {
    throw $ct_jl_UnsupportedOperationException__T__(new $c_jl_UnsupportedOperationException(), "tail of empty lazy list");
  } else {
    return $as_sci_LazyList(this.rawTail__O());
  }
});
$c_sci_LazyList.prototype.scala$collection$immutable$LazyList$$knownNonEmpty__Z = (function() {
  return ($p_sci_LazyList__isEvaluated__Z(this) && (!this.isEmpty__Z()));
});
$c_sci_LazyList.prototype.force__sci_LazyList = (function() {
  var these = this;
  var those = this;
  if ((!$n(these).isEmpty__Z())) {
    these = $n(these).tail__sci_LazyList();
  }
  while ((those !== these)) {
    if ($n(these).isEmpty__Z()) {
      return this;
    }
    these = $n(these).tail__sci_LazyList();
    if ($n(these).isEmpty__Z()) {
      return this;
    }
    these = $n(these).tail__sci_LazyList();
    if ((these === those)) {
      return this;
    }
    those = $n(those).tail__sci_LazyList();
  }
  return this;
});
$c_sci_LazyList.prototype.iterator__sc_Iterator = (function() {
  return ($p_sci_LazyList__knownIsEmpty__Z(this) ? $n($m_sc_Iterator$()).empty__sc_Iterator() : new $c_sci_LazyList$LazyIterator(this));
});
$c_sci_LazyList.prototype.className__T = (function() {
  return "LazyList";
});
$c_sci_LazyList.prototype.drop__I__sci_LazyList = (function(n) {
  return ((n <= 0) ? this : ($p_sci_LazyList__knownIsEmpty__Z(this) ? $n($m_sci_LazyList$()).sci_LazyList$__f_scala$collection$immutable$LazyList$$$Empty : $n($m_sci_LazyList$()).scala$collection$immutable$LazyList$$$dropImpl__sci_LazyList__I__sci_LazyList(this, n)));
});
$c_sci_LazyList.prototype.addString__scm_StringBuilder__T__T__T__scm_StringBuilder = (function(sb, start, sep, end) {
  this.force__sci_LazyList();
  $p_sci_LazyList__addStringNoForce__jl_StringBuilder__T__T__T__jl_StringBuilder(this, $n(sb).underlying__jl_StringBuilder(), start, sep, end);
  return sb;
});
$c_sci_LazyList.prototype.toString__T = (function() {
  return $n($p_sci_LazyList__addStringNoForce__jl_StringBuilder__T__T__T__jl_StringBuilder(this, $ct_jl_StringBuilder__T__(new $c_jl_StringBuilder(), this.className__T()), "(", ", ", ")")).toString__T();
});
$c_sci_LazyList.prototype.tail__O = (function() {
  return this.tail__sci_LazyList();
});
$c_sci_LazyList.prototype.drop__I__O = (function(n) {
  return this.drop__I__sci_LazyList(n);
});
$c_sci_LazyList.prototype.apply__O__O = (function(v1) {
  return this.apply__I__O($uI(v1));
});
function $as_sci_LazyList(obj) {
  return (((obj instanceof $c_sci_LazyList) || (obj === null)) ? obj : $throwClassCastException(obj, "scala.collection.immutable.LazyList"));
}
function $isArrayOf_sci_LazyList(obj, depth) {
  return (!(!(((obj && obj.$classData) && (obj.$classData.arrayDepth === depth)) && obj.$classData.arrayBase.ancestors.sci_LazyList)));
}
function $asArrayOf_sci_LazyList(obj, depth) {
  return (($isArrayOf_sci_LazyList(obj, depth) || (obj === null)) ? obj : $throwArrayCastException(obj, "Lscala.collection.immutable.LazyList;", depth));
}
var $d_sci_LazyList = new $TypeData().initClass($c_sci_LazyList, "scala.collection.immutable.LazyList", ({
  sci_LazyList: 1,
  sci_LazyListBase: 1,
  sci_AbstractSeq: 1,
  sc_AbstractSeq: 1,
  sc_AbstractIterable: 1,
  sc_IterableOnce: 1,
  sc_IterableOnceOps: 1,
  sc_IterableOps: 1,
  sc_IterableFactoryDefaults: 1,
  sc_Iterable: 1,
  F1: 1,
  s_PartialFunction: 1,
  sc_SeqOps: 1,
  s_Equals: 1,
  sc_Seq: 1,
  sci_Iterable: 1,
  sci_SeqOps: 1,
  sci_Seq: 1,
  Ljava_io_Serializable: 1,
  sc_LinearSeqOps: 1,
  sc_LinearSeq: 1,
  sci_LinearSeqOps: 1,
  sci_LinearSeq: 1
}));
function $p_sci_Range__fail__E($thiz) {
  $n($m_sci_Range$()).scala$collection$immutable$Range$$fail__I__I__I__Z__E($thiz.start__I(), $thiz.end__I(), $thiz.step__I(), $thiz.isInclusive__Z());
}
function $p_sci_Range__isInexact$1__Z($thiz) {
  return ($thiz.isInclusive__Z() ? ($thiz.sci_Range__f_scala$collection$immutable$Range$$lastElement !== $thiz.end__I()) : ((($thiz.sci_Range__f_scala$collection$immutable$Range$$lastElement + $thiz.step__I()) | 0) !== $thiz.end__I()));
}
function $ct_sci_Range__I__I__I__($thiz, start, end, step) {
  $thiz.sci_Range__f_start = start;
  $thiz.sci_Range__f_end = end;
  $thiz.sci_Range__f_step = step;
  $ct_sci_AbstractSeq__($thiz);
  $f_sc_IndexedSeqOps__$init$__V($thiz);
  $f_sc_IndexedSeq__$init$__V($thiz);
  $f_sci_IndexedSeqOps__$init$__V($thiz);
  $f_sci_IndexedSeq__$init$__V($thiz);
  $f_sc_StrictOptimizedIterableOps__$init$__V($thiz);
  $f_sc_StrictOptimizedSeqOps__$init$__V($thiz);
  $f_sci_StrictOptimizedSeqOps__$init$__V($thiz);
  $thiz.sci_Range__f_isEmpty = ($thiz.isInclusive__Z() ? ((step >= 0) ? (start > end) : (start < end)) : ((step >= 0) ? (start >= end) : (start <= end)));
  if ((step === 0)) {
    throw $ct_jl_IllegalArgumentException__T__(new $c_jl_IllegalArgumentException(), "step cannot be 0.");
  }
  var stepSign = (step >> 31);
  var gap = (((((end - start) | 0) ^ stepSign) - stepSign) | 0);
  var absStep = (((step ^ stepSign) - stepSign) | 0);
  var div = $s_jl_Integer__divideUnsigned__I__I__I(gap, absStep);
  $thiz.sci_Range__f_scala$collection$immutable$Range$$numRangeElements = (($thiz.isInclusive__Z() || (Math.imul(absStep, div) !== gap)) ? ((div + 1) | 0) : div);
  $thiz.sci_Range__f_scala$collection$immutable$Range$$lastElement = (((((step + 1) | 0) & (-3)) === 0) ? ($thiz.isInclusive__Z() ? end : ((end - step) | 0)) : $thiz.scala$collection$immutable$Range$$locationAfterN__I__I((($thiz.sci_Range__f_scala$collection$immutable$Range$$numRangeElements - 1) | 0)));
  return $thiz;
}
/** @constructor */
function $c_sci_Range() {
  this.sci_Range__f_start = 0;
  this.sci_Range__f_end = 0;
  this.sci_Range__f_step = 0;
  this.sci_Range__f_isEmpty = false;
  this.sci_Range__f_scala$collection$immutable$Range$$numRangeElements = 0;
  this.sci_Range__f_scala$collection$immutable$Range$$lastElement = 0;
}
$c_sci_Range.prototype = new $h_sci_AbstractSeq();
$c_sci_Range.prototype.constructor = $c_sci_Range;
/** @constructor */
function $h_sci_Range() {
}
$h_sci_Range.prototype = $c_sci_Range.prototype;
$c_sci_Range.prototype.stringPrefix__T = (function() {
  return $f_sc_IndexedSeq__stringPrefix__T(this);
});
$c_sci_Range.prototype.view__sc_IndexedSeqView = (function() {
  return $f_sc_IndexedSeqOps__view__sc_IndexedSeqView(this);
});
$c_sci_Range.prototype.lengthCompare__I__I = (function(len) {
  return $f_sc_IndexedSeqOps__lengthCompare__I__I(this, len);
});
$c_sci_Range.prototype.knownSize__I = (function() {
  return $f_sc_IndexedSeqOps__knownSize__I(this);
});
$c_sci_Range.prototype.start__I = (function() {
  return this.sci_Range__f_start;
});
$c_sci_Range.prototype.end__I = (function() {
  return this.sci_Range__f_end;
});
$c_sci_Range.prototype.step__I = (function() {
  return this.sci_Range__f_step;
});
$c_sci_Range.prototype.iterator__sc_Iterator = (function() {
  return new $c_sci_RangeIterator(this.start__I(), this.step__I(), this.sci_Range__f_scala$collection$immutable$Range$$lastElement, this.isEmpty__Z());
});
$c_sci_Range.prototype.isEmpty__Z = (function() {
  return this.sci_Range__f_isEmpty;
});
$c_sci_Range.prototype.length__I = (function() {
  return (this.isEmpty__Z() ? 0 : ((this.sci_Range__f_scala$collection$immutable$Range$$numRangeElements > 0) ? this.sci_Range__f_scala$collection$immutable$Range$$numRangeElements : $p_sci_Range__fail__E(this)));
});
$c_sci_Range.prototype.scala$collection$immutable$Range$$locationAfterN__I__I = (function(n) {
  return ((this.start__I() + Math.imul(this.step__I(), n)) | 0);
});
$c_sci_Range.prototype.scala$collection$immutable$Range$$validateMaxLength__V = (function() {
  if (((this.sci_Range__f_scala$collection$immutable$Range$$numRangeElements <= 0) && (!this.isEmpty__Z()))) {
    $p_sci_Range__fail__E(this);
  }
});
$c_sci_Range.prototype.apply__I__I = (function(idx) {
  return this.apply$mcII$sp__I__I(idx);
});
$c_sci_Range.prototype.foreach__F1__V = (function(f) {
  if ((!this.isEmpty__Z())) {
    var i = this.start__I();
    while (true) {
      $n(f).apply__O__O(i);
      if ((i === this.sci_Range__f_scala$collection$immutable$Range$$lastElement)) {
        return (void 0);
      }
      i = ((i + this.step__I()) | 0);
    }
  }
});
$c_sci_Range.prototype.hashCode__I = (function() {
  return ((this.length__I() >= 2) ? $n($m_s_util_hashing_MurmurHash3$()).rangeHash__I__I__I__I(this.start__I(), this.step__I(), this.sci_Range__f_scala$collection$immutable$Range$$lastElement) : $f_sc_Seq__hashCode__I(this));
});
$c_sci_Range.prototype.toString__T = (function() {
  var preposition = (this.isInclusive__Z() ? "to" : "until");
  var stepped = ((this.step__I() === 1) ? "" : (" by " + this.step__I()));
  var prefix = (this.isEmpty__Z() ? "empty " : ($p_sci_Range__isInexact$1__Z(this) ? "inexact " : ""));
  return (((((((("" + prefix) + "Range ") + this.start__I()) + " ") + preposition) + " ") + this.end__I()) + stepped);
});
$c_sci_Range.prototype.className__T = (function() {
  return "Range";
});
$c_sci_Range.prototype.apply$mcII$sp__I__I = (function(idx) {
  if ((((idx < 0) || (idx >= this.sci_Range__f_scala$collection$immutable$Range$$numRangeElements)) || this.isEmpty__Z())) {
    this.scala$collection$immutable$Range$$validateMaxLength__V();
    var max = (this.isEmpty__Z() ? (-1) : ((this.sci_Range__f_scala$collection$immutable$Range$$numRangeElements - 1) | 0));
    throw $ct_jl_IndexOutOfBoundsException__T__(new $c_jl_IndexOutOfBoundsException(), (((("" + idx) + " is out of bounds (min 0, max ") + max) + ")"));
  } else {
    return this.scala$collection$immutable$Range$$locationAfterN__I__I(idx);
  }
});
$c_sci_Range.prototype.apply__O__O = (function(v1) {
  return this.apply__I__I($uI(v1));
});
$c_sci_Range.prototype.apply__I__O = (function(i) {
  return this.apply__I__I(i);
});
/** @constructor */
function $c_sci_Range$Exclusive(start, end, step) {
  this.sci_Range__f_start = 0;
  this.sci_Range__f_end = 0;
  this.sci_Range__f_step = 0;
  this.sci_Range__f_isEmpty = false;
  this.sci_Range__f_scala$collection$immutable$Range$$numRangeElements = 0;
  this.sci_Range__f_scala$collection$immutable$Range$$lastElement = 0;
  $ct_sci_Range__I__I__I__(this, start, end, step);
}
$c_sci_Range$Exclusive.prototype = new $h_sci_Range();
$c_sci_Range$Exclusive.prototype.constructor = $c_sci_Range$Exclusive;
/** @constructor */
function $h_sci_Range$Exclusive() {
}
$h_sci_Range$Exclusive.prototype = $c_sci_Range$Exclusive.prototype;
$c_sci_Range$Exclusive.prototype.isInclusive__Z = (function() {
  return false;
});
var $d_sci_Range$Exclusive = new $TypeData().initClass($c_sci_Range$Exclusive, "scala.collection.immutable.Range$Exclusive", ({
  sci_Range$Exclusive: 1,
  sci_Range: 1,
  sci_AbstractSeq: 1,
  sc_AbstractSeq: 1,
  sc_AbstractIterable: 1,
  sc_IterableOnce: 1,
  sc_IterableOnceOps: 1,
  sc_IterableOps: 1,
  sc_IterableFactoryDefaults: 1,
  sc_Iterable: 1,
  F1: 1,
  s_PartialFunction: 1,
  sc_SeqOps: 1,
  s_Equals: 1,
  sc_Seq: 1,
  sci_Iterable: 1,
  sci_SeqOps: 1,
  sci_Seq: 1,
  sci_IndexedSeq: 1,
  sc_IndexedSeqOps: 1,
  sc_IndexedSeq: 1,
  sci_IndexedSeqOps: 1,
  sci_StrictOptimizedSeqOps: 1,
  sc_StrictOptimizedIterableOps: 1,
  sc_StrictOptimizedSeqOps: 1,
  Ljava_io_Serializable: 1
}));
function $ct_sci_Vector__AO__($thiz, prefix1) {
  $thiz.sci_Vector__f_prefix1 = prefix1;
  $ct_sci_AbstractSeq__($thiz);
  $f_sc_IndexedSeqOps__$init$__V($thiz);
  $f_sc_IndexedSeq__$init$__V($thiz);
  $f_sci_IndexedSeqOps__$init$__V($thiz);
  $f_sci_IndexedSeq__$init$__V($thiz);
  $f_sc_StrictOptimizedIterableOps__$init$__V($thiz);
  $f_sc_StrictOptimizedSeqOps__$init$__V($thiz);
  $f_sci_StrictOptimizedSeqOps__$init$__V($thiz);
  $f_scg_DefaultSerializable__$init$__V($thiz);
  return $thiz;
}
/** @constructor */
function $c_sci_Vector() {
  this.sci_Vector__f_prefix1 = null;
}
$c_sci_Vector.prototype = new $h_sci_AbstractSeq();
$c_sci_Vector.prototype.constructor = $c_sci_Vector;
/** @constructor */
function $h_sci_Vector() {
}
$h_sci_Vector.prototype = $c_sci_Vector.prototype;
$c_sci_Vector.prototype.view__sc_IndexedSeqView = (function() {
  return $f_sc_IndexedSeqOps__view__sc_IndexedSeqView(this);
});
$c_sci_Vector.prototype.lengthCompare__I__I = (function(len) {
  return $f_sc_IndexedSeqOps__lengthCompare__I__I(this, len);
});
$c_sci_Vector.prototype.knownSize__I = (function() {
  return $f_sc_IndexedSeqOps__knownSize__I(this);
});
$c_sci_Vector.prototype.stringPrefix__T = (function() {
  return $f_sc_IndexedSeq__stringPrefix__T(this);
});
$c_sci_Vector.prototype.prefix1__AO = (function() {
  return this.sci_Vector__f_prefix1;
});
$c_sci_Vector.prototype.length__I = (function() {
  return ((this instanceof $c_sci_BigVector) ? $n($as_sci_BigVector(this)).length0__I() : $n(this.prefix1__AO()).u.length);
});
$c_sci_Vector.prototype.iterator__sc_Iterator = (function() {
  return ((this === $m_sci_Vector0$()) ? $n($m_sci_Vector$()).sci_Vector$__f_scala$collection$immutable$Vector$$$emptyIterator : new $c_sci_NewVectorIterator(this, this.length__I(), this.vectorSliceCount__I()));
});
$c_sci_Vector.prototype.className__T = (function() {
  return "Vector";
});
function $ct_sci_List__($thiz) {
  $ct_sci_AbstractSeq__($thiz);
  $f_sc_LinearSeqOps__$init$__V($thiz);
  $f_sc_LinearSeq__$init$__V($thiz);
  $f_sci_LinearSeq__$init$__V($thiz);
  $f_sc_StrictOptimizedIterableOps__$init$__V($thiz);
  $f_sc_StrictOptimizedSeqOps__$init$__V($thiz);
  $f_sc_StrictOptimizedLinearSeqOps__$init$__V($thiz);
  $f_sci_StrictOptimizedSeqOps__$init$__V($thiz);
  $f_scg_DefaultSerializable__$init$__V($thiz);
  return $thiz;
}
function $p_sci_List__loop$2__I__I__sci_List__I($thiz, len$1, i, xs) {
  var xs$tailLocal1 = xs;
  var i$tailLocal1 = i;
  while (true) {
    if ((i$tailLocal1 === len$1)) {
      return ($n(xs$tailLocal1).isEmpty__Z() ? 0 : 1);
    } else if ($n(xs$tailLocal1).isEmpty__Z()) {
      return (-1);
    } else {
      var i$tailLocal1$tmp1 = ((i$tailLocal1 + 1) | 0);
      var xs$tailLocal1$tmp1 = $as_sci_List($n(xs$tailLocal1).tail__O());
      i$tailLocal1 = i$tailLocal1$tmp1;
      xs$tailLocal1 = xs$tailLocal1$tmp1;
    }
  }
}
/** @constructor */
function $c_sci_List() {
}
$c_sci_List.prototype = new $h_sci_AbstractSeq();
$c_sci_List.prototype.constructor = $c_sci_List;
/** @constructor */
function $h_sci_List() {
}
$h_sci_List.prototype = $c_sci_List.prototype;
$c_sci_List.prototype.apply__I__O = (function(n) {
  return $f_sc_LinearSeqOps__apply__I__O(this, n);
});
$c_sci_List.prototype.stringPrefix__T = (function() {
  return $f_sc_LinearSeq__stringPrefix__T(this);
});
$c_sci_List.prototype.drop__I__sc_LinearSeq = (function(n) {
  return $f_sc_StrictOptimizedLinearSeqOps__drop__I__sc_LinearSeq(this, n);
});
$c_sci_List.prototype.isEmpty__Z = (function() {
  return (this === $m_sci_Nil$());
});
$c_sci_List.prototype.length__I = (function() {
  var these = this;
  var len = 0;
  while ((!$n(these).isEmpty__Z())) {
    len = ((len + 1) | 0);
    these = $as_sci_List($n(these).tail__O());
  }
  return len;
});
$c_sci_List.prototype.lengthCompare__I__I = (function(len) {
  return ((len < 0) ? 1 : $p_sci_List__loop$2__I__I__sci_List__I(this, len, 0, $as_sci_List(this.coll__sc_Iterable())));
});
$c_sci_List.prototype.className__T = (function() {
  return "List";
});
$c_sci_List.prototype.drop__I__O = (function(n) {
  return this.drop__I__sc_LinearSeq(n);
});
$c_sci_List.prototype.apply__O__O = (function(v1) {
  return this.apply__I__O($uI(v1));
});
function $as_sci_List(obj) {
  return (((obj instanceof $c_sci_List) || (obj === null)) ? obj : $throwClassCastException(obj, "scala.collection.immutable.List"));
}
function $isArrayOf_sci_List(obj, depth) {
  return (!(!(((obj && obj.$classData) && (obj.$classData.arrayDepth === depth)) && obj.$classData.arrayBase.ancestors.sci_List)));
}
function $asArrayOf_sci_List(obj, depth) {
  return (($isArrayOf_sci_List(obj, depth) || (obj === null)) ? obj : $throwArrayCastException(obj, "Lscala.collection.immutable.List;", depth));
}
function $ct_sci_VectorImpl__AO__($thiz, _prefix1) {
  $ct_sci_Vector__AO__($thiz, _prefix1);
  return $thiz;
}
/** @constructor */
function $c_sci_VectorImpl() {
  this.sci_Vector__f_prefix1 = null;
}
$c_sci_VectorImpl.prototype = new $h_sci_Vector();
$c_sci_VectorImpl.prototype.constructor = $c_sci_VectorImpl;
/** @constructor */
function $h_sci_VectorImpl() {
}
$h_sci_VectorImpl.prototype = $c_sci_VectorImpl.prototype;
function $ct_sci_BigVector__AO__AO__I__($thiz, _prefix1, suffix1, length0) {
  $thiz.sci_BigVector__f_suffix1 = suffix1;
  $thiz.sci_BigVector__f_length0 = length0;
  $ct_sci_VectorImpl__AO__($thiz, _prefix1);
  return $thiz;
}
/** @constructor */
function $c_sci_BigVector() {
  this.sci_Vector__f_prefix1 = null;
  this.sci_BigVector__f_suffix1 = null;
  this.sci_BigVector__f_length0 = 0;
}
$c_sci_BigVector.prototype = new $h_sci_VectorImpl();
$c_sci_BigVector.prototype.constructor = $c_sci_BigVector;
/** @constructor */
function $h_sci_BigVector() {
}
$h_sci_BigVector.prototype = $c_sci_BigVector.prototype;
$c_sci_BigVector.prototype.length0__I = (function() {
  return this.sci_BigVector__f_length0;
});
function $as_sci_BigVector(obj) {
  return (((obj instanceof $c_sci_BigVector) || (obj === null)) ? obj : $throwClassCastException(obj, "scala.collection.immutable.BigVector"));
}
function $isArrayOf_sci_BigVector(obj, depth) {
  return (!(!(((obj && obj.$classData) && (obj.$classData.arrayDepth === depth)) && obj.$classData.arrayBase.ancestors.sci_BigVector)));
}
function $asArrayOf_sci_BigVector(obj, depth) {
  return (($isArrayOf_sci_BigVector(obj, depth) || (obj === null)) ? obj : $throwArrayCastException(obj, "Lscala.collection.immutable.BigVector;", depth));
}
/** @constructor */
function $c_sci_Nil$() {
  this.sci_Nil$__f_EmptyUnzip = null;
  $ct_sci_List__(this);
  $n_sci_Nil$ = this;
  $f_s_Product__$init$__V(this);
  this.sci_Nil$__f_EmptyUnzip = $n($m_T2$()).apply__O__O__T2($m_sci_Nil$(), $m_sci_Nil$());
}
$c_sci_Nil$.prototype = new $h_sci_List();
$c_sci_Nil$.prototype.constructor = $c_sci_Nil$;
/** @constructor */
function $h_sci_Nil$() {
}
$h_sci_Nil$.prototype = $c_sci_Nil$.prototype;
$c_sci_Nil$.prototype.productIterator__sc_Iterator = (function() {
  return $f_s_Product__productIterator__sc_Iterator(this);
});
$c_sci_Nil$.prototype.productArity__I = (function() {
  return 0;
});
$c_sci_Nil$.prototype.productPrefix__T = (function() {
  return "Nil";
});
$c_sci_Nil$.prototype.productElement__I__O = (function(n) {
  var x20 = n;
  throw $ct_jl_IndexOutOfBoundsException__I__(new $c_jl_IndexOutOfBoundsException(), n);
});
$c_sci_Nil$.prototype.head__E = (function() {
  throw new $c_ju_NoSuchElementException("head of empty list");
});
$c_sci_Nil$.prototype.tail__E = (function() {
  throw $ct_jl_UnsupportedOperationException__T__(new $c_jl_UnsupportedOperationException(), "tail of empty list");
});
$c_sci_Nil$.prototype.knownSize__I = (function() {
  return 0;
});
$c_sci_Nil$.prototype.iterator__sc_Iterator = (function() {
  return $n($m_sc_Iterator$()).empty__sc_Iterator();
});
$c_sci_Nil$.prototype.head__O = (function() {
  this.head__E();
});
$c_sci_Nil$.prototype.tail__O = (function() {
  this.tail__E();
});
var $d_sci_Nil$ = new $TypeData().initClass($c_sci_Nil$, "scala.collection.immutable.Nil$", ({
  sci_Nil$: 1,
  sci_List: 1,
  sci_AbstractSeq: 1,
  sc_AbstractSeq: 1,
  sc_AbstractIterable: 1,
  sc_IterableOnce: 1,
  sc_IterableOnceOps: 1,
  sc_IterableOps: 1,
  sc_IterableFactoryDefaults: 1,
  sc_Iterable: 1,
  F1: 1,
  s_PartialFunction: 1,
  sc_SeqOps: 1,
  s_Equals: 1,
  sc_Seq: 1,
  sci_Iterable: 1,
  sci_SeqOps: 1,
  sci_Seq: 1,
  sc_LinearSeqOps: 1,
  sc_LinearSeq: 1,
  sci_LinearSeqOps: 1,
  sci_LinearSeq: 1,
  sc_StrictOptimizedIterableOps: 1,
  sc_StrictOptimizedSeqOps: 1,
  sc_StrictOptimizedLinearSeqOps: 1,
  sci_StrictOptimizedSeqOps: 1,
  Ljava_io_Serializable: 1,
  scg_DefaultSerializable: 1,
  s_Product: 1
}));
var $n_sci_Nil$;
function $m_sci_Nil$() {
  if ((!$n_sci_Nil$)) {
    $n_sci_Nil$ = new $c_sci_Nil$();
  }
  return $n_sci_Nil$;
}
/** @constructor */
function $c_sci_Vector0$() {
  this.sci_Vector__f_prefix1 = null;
  this.sci_BigVector__f_suffix1 = null;
  this.sci_BigVector__f_length0 = 0;
  $ct_sci_BigVector__AO__AO__I__(this, $n($m_sci_VectorStatics$()).empty1__AO(), $n($m_sci_VectorStatics$()).empty1__AO(), 0);
  $n_sci_Vector0$ = this;
}
$c_sci_Vector0$.prototype = new $h_sci_BigVector();
$c_sci_Vector0$.prototype.constructor = $c_sci_Vector0$;
/** @constructor */
function $h_sci_Vector0$() {
}
$h_sci_Vector0$.prototype = $c_sci_Vector0$.prototype;
$c_sci_Vector0$.prototype.apply__I__E = (function(index) {
  var $x_1 = $n(this.ioob__I__jl_IndexOutOfBoundsException(index));
  throw (($x_1 instanceof $c_sjs_js_JavaScriptException) ? $x_1.sjs_js_JavaScriptException__f_exception : $x_1);
});
$c_sci_Vector0$.prototype.vectorSliceCount__I = (function() {
  return 0;
});
$c_sci_Vector0$.prototype.vectorSlice__I__AO = (function(idx) {
  return $asArrayOf_O(null, 1);
});
$c_sci_Vector0$.prototype.ioob__I__jl_IndexOutOfBoundsException = (function(index) {
  return $ct_jl_IndexOutOfBoundsException__T__(new $c_jl_IndexOutOfBoundsException(), (("" + index) + " is out of bounds (empty vector)"));
});
$c_sci_Vector0$.prototype.apply__I__O = (function(i) {
  this.apply__I__E(i);
});
$c_sci_Vector0$.prototype.apply__O__O = (function(v1) {
  this.apply__I__E($uI(v1));
});
var $d_sci_Vector0$ = new $TypeData().initClass($c_sci_Vector0$, "scala.collection.immutable.Vector0$", ({
  sci_Vector0$: 1,
  sci_BigVector: 1,
  sci_VectorImpl: 1,
  sci_Vector: 1,
  sci_AbstractSeq: 1,
  sc_AbstractSeq: 1,
  sc_AbstractIterable: 1,
  sc_IterableOnce: 1,
  sc_IterableOnceOps: 1,
  sc_IterableOps: 1,
  sc_IterableFactoryDefaults: 1,
  sc_Iterable: 1,
  F1: 1,
  s_PartialFunction: 1,
  sc_SeqOps: 1,
  s_Equals: 1,
  sc_Seq: 1,
  sci_Iterable: 1,
  sci_SeqOps: 1,
  sci_Seq: 1,
  sc_IndexedSeqOps: 1,
  sc_IndexedSeq: 1,
  sci_IndexedSeqOps: 1,
  sci_IndexedSeq: 1,
  sc_StrictOptimizedIterableOps: 1,
  sc_StrictOptimizedSeqOps: 1,
  sci_StrictOptimizedSeqOps: 1,
  Ljava_io_Serializable: 1,
  scg_DefaultSerializable: 1
}));
var $n_sci_Vector0$;
function $m_sci_Vector0$() {
  if ((!$n_sci_Vector0$)) {
    $n_sci_Vector0$ = new $c_sci_Vector0$();
  }
  return $n_sci_Vector0$;
}
function $ct_scm_StringBuilder__jl_StringBuilder__($thiz, underlying) {
  $thiz.scm_StringBuilder__f_underlying = underlying;
  $ct_scm_AbstractSeq__($thiz);
  $f_scm_Growable__$init$__V($thiz);
  $f_scm_Builder__$init$__V($thiz);
  $f_sc_IndexedSeqOps__$init$__V($thiz);
  $f_sc_IndexedSeq__$init$__V($thiz);
  $f_scm_IndexedSeqOps__$init$__V($thiz);
  $f_scm_IndexedSeq__$init$__V($thiz);
  return $thiz;
}
function $ct_scm_StringBuilder__($thiz) {
  $ct_scm_StringBuilder__jl_StringBuilder__($thiz, $ct_jl_StringBuilder__(new $c_jl_StringBuilder()));
  return $thiz;
}
/** @constructor */
function $c_scm_StringBuilder() {
  this.scm_StringBuilder__f_underlying = null;
}
$c_scm_StringBuilder.prototype = new $h_scm_AbstractSeq();
$c_scm_StringBuilder.prototype.constructor = $c_scm_StringBuilder;
/** @constructor */
function $h_scm_StringBuilder() {
}
$h_scm_StringBuilder.prototype = $c_scm_StringBuilder.prototype;
$c_scm_StringBuilder.prototype.iterator__sc_Iterator = (function() {
  return $f_sc_IndexedSeqOps__iterator__sc_Iterator(this);
});
$c_scm_StringBuilder.prototype.view__sc_IndexedSeqView = (function() {
  return $f_sc_IndexedSeqOps__view__sc_IndexedSeqView(this);
});
$c_scm_StringBuilder.prototype.lengthCompare__I__I = (function(len) {
  return $f_sc_IndexedSeqOps__lengthCompare__I__I(this, len);
});
$c_scm_StringBuilder.prototype.stringPrefix__T = (function() {
  return $f_sc_IndexedSeq__stringPrefix__T(this);
});
$c_scm_StringBuilder.prototype.underlying__jl_StringBuilder = (function() {
  return this.scm_StringBuilder__f_underlying;
});
$c_scm_StringBuilder.prototype.apply__I__C = (function(i) {
  return $n(this.underlying__jl_StringBuilder()).charAt__I__C(i);
});
$c_scm_StringBuilder.prototype.length__I = (function() {
  return $n(this.underlying__jl_StringBuilder()).length__I();
});
$c_scm_StringBuilder.prototype.knownSize__I = (function() {
  return $f_sc_IndexedSeqOps__knownSize__I(this);
});
$c_scm_StringBuilder.prototype.result__T = (function() {
  return $n(this.underlying__jl_StringBuilder()).toString__T();
});
$c_scm_StringBuilder.prototype.toString__T = (function() {
  return this.result__T();
});
$c_scm_StringBuilder.prototype.isEmpty__Z = (function() {
  return ($n(this.underlying__jl_StringBuilder()).length__I() === 0);
});
$c_scm_StringBuilder.prototype.apply__I__O = (function(i) {
  return $bC(this.apply__I__C(i));
});
$c_scm_StringBuilder.prototype.apply__O__O = (function(v1) {
  return $bC(this.apply__I__C($uI(v1)));
});
var $d_scm_StringBuilder = new $TypeData().initClass($c_scm_StringBuilder, "scala.collection.mutable.StringBuilder", ({
  scm_StringBuilder: 1,
  scm_AbstractSeq: 1,
  sc_AbstractSeq: 1,
  sc_AbstractIterable: 1,
  sc_IterableOnce: 1,
  sc_IterableOnceOps: 1,
  sc_IterableOps: 1,
  sc_IterableFactoryDefaults: 1,
  sc_Iterable: 1,
  F1: 1,
  s_PartialFunction: 1,
  sc_SeqOps: 1,
  s_Equals: 1,
  sc_Seq: 1,
  scm_Iterable: 1,
  jl_Cloneable: 1,
  scm_Cloneable: 1,
  scm_SeqOps: 1,
  scm_Seq: 1,
  scm_Clearable: 1,
  scm_Growable: 1,
  scm_Builder: 1,
  scm_ReusableBuilder: 1,
  sc_IndexedSeqOps: 1,
  sc_IndexedSeq: 1,
  scm_IndexedSeqOps: 1,
  scm_IndexedSeq: 1,
  jl_CharSequence: 1,
  Ljava_io_Serializable: 1
}));
pickHighlight = (function(arg, arg$2, arg$3) {
  var prep0 = arg;
  var prep1 = arg$2;
  var prep2 = $uD(arg$3);
  return $n($m_LDirector$()).pick__sjs_js_Array__sjs_js_Array__D__sjs_js_Array(prep0, prep1, prep2);
});
$s_LBoot__main__AT__V(new ($d_T.getArrayOf().constr)([]));
}).call(this);

window.pickHighlight=pickHighlight;
