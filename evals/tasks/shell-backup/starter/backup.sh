#!/bin/bash
src=$1
dst=$2
mkdir -p $dst
for f in $(ls $src); do
  cp $src/$f $dst/
done
