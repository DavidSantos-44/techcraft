/* Development-only numeric oracle against the independently published MIT Cubiomes API (e61f90580). No external code in TechCraft binaries. */
#include <stdio.h>
#include <stdint.h>
#include "finders.h"
int main(void){
  uint64_t seeds[]={0,1,42,123456,UINT64_MAX,0x123456789abcdefULL,0x8000000000000000ULL,0x7fffffffffffffffULL};
  int coords[][2]={{0,0},{-1,-1},{-97,121},{470,-25},{-1280,-92},{610,210},{-887,828},{100,100}};
  Piece p[END_CITY_PIECES_MAX];
  for(int s=0;s<8;s++)for(int c=0;c<8;c++){
    int n=getEndCityPieces(p,seeds[s],coords[c][0],coords[c][1]);
    if(n<4||n>END_CITY_PIECES_MAX)return 1;
    printf("S %llu %d %d %d\n",(unsigned long long)seeds[s],coords[c][0],coords[c][1],n);
    for(int i=0;i<n;i++)printf("P %s %d %d %d %d %d %d %d %d %d %d\n",p[i].name,p[i].rot,p[i].pos.x,p[i].pos.y,p[i].pos.z,p[i].bb0.x,p[i].bb0.y,p[i].bb0.z,p[i].bb1.x,p[i].bb1.y,p[i].bb1.z);
  }
}
