#include <stdint.h>
int main(void) {
    int64_t a=0,b=0,c=0,d=0,e=0,f=0,g=0,h=0,i1=0,j=0,k=0,l=0,m=0,n=0,o=0,p=0,q=0,r=0,s=0,t=0,idx=0;
    while (idx < 5000000) {
        a+=1; b+=2; c+=3; d+=4; e+=5;
        f+=6; g+=7; h+=8; i1+=9; j+=10;
        k+=11; l+=12; m+=13; n+=14; o+=15;
        p+=16; q+=17; r+=18; s+=19; t+=20;
        idx++;
    }
    return (int)(a+b+c+d+e+f+g+h+i1+j+k+l+m+n+o+p+q+r+s+t);
}
